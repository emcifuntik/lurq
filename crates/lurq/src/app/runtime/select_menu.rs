//! The open `Select` menu: building its overlay each pass and the keyboard
//! defaults of a focused select.

use std::sync::Arc;

use super::{FocusTarget, Tree, clamp_overlay_position, find_node_by_id, overlay_position, resolve_overlay_collision};
use crate::{
  app::{
    ctx::{CollisionStrategy, Placement},
    events::{MouseButton, MouseEvent},
    theme::Theme,
  },
  core::{ElementRect, NodeId},
  layout::{Alignment, Size, layout_kind::Justify, layout_result::LayoutResult},
  node::{
    EventHandler, HitTestBehavior, Node, NodeUpdate, SelectAdornmentState, SelectCheckmarkPosition, SelectPartStyle,
    SelectStyle, SpacingValue, Style, SyntheticNodeRole,
    border::ThemedBorderRadius,
    dimension::Dimension,
    node_kind::{NodeKind, SelectState, TextOverflow},
    radius_value::RadiusValue,
    select_state::OptionTip,
    select_style::SelectOptionState,
  },
  time::Instant,
};

/// How near the end of its box's side the arrow of an option's tooltip goes: clear of the box's corner.
const TIP_ARROW_INSET: f32 = 10.0;

/// Minimum option row height when the option part sets none.
const SELECT_OPTION_ROW_HEIGHT: f32 = 34.0;

/// The layers of an open select: its list, and the tooltip of one of its options beside it.
pub(super) struct SelectLayers {
  pub(super) menu: Node,
  /// The tooltip of the option the pointer rests on or the keys highlighted, once its wait is over.
  pub(super) tip: Option<Node>,
  /// When that tooltip shows, while it waits: the list is built again then.
  pub(super) tip_at: Option<Instant>,
}

/// Builds the menu of an open select below (or, without room, above) the
/// trigger at `bounds`. `measure` lays the menu out so its real height places
/// it and the option the state asks to reveal is scrolled into view. `now` is
/// the clock of the pass, which an option's tooltip counts its wait on, and
/// `theme` the theme of the subtree the select is in, where that has one.
pub(super) fn build_select_menu(
  state: &SelectState,
  bounds: ElementRect,
  viewport: Size,
  now: Instant,
  theme: Option<&Theme>,
  measure: &mut dyn FnMut(&Node) -> LayoutResult,
) -> SelectLayers {
  let style = state.style();
  let labels = state.labels();
  // The row over the options, which is typed in, and the options what is typed leaves out.
  let search = state.search_row();
  let hidden = state.hidden();
  let is_hidden = |index: usize| hidden.get(index).copied().unwrap_or(false);
  let shown: Vec<usize> = (0..labels.len()).filter(|index| !is_hidden(*index)).collect();
  // The corners of the list are those of its first and last option: not of an option under the search row.
  let edges = |index: usize| Edges {
    first: search.is_none() && shown.first() == Some(&index),
    last: shown.last() == Some(&index),
  };
  // A group's separator and label are rows of their own: where each option's row is among them, where it has one.
  let mut rows = Vec::with_capacity(labels.len());
  let mut positions = vec![None; labels.len()];
  // What the row before is: an option is that far from an option before it, and from its group's label.
  let mut before = Before::Nothing;
  // The group whose first option is not come to yet: its label is over the first of its options the list shows, and
  // nowhere while it shows none of them.
  let mut starting = None;
  for (index, label) in labels.iter().enumerate() {
    if let Some(group) = state.group(index) {
      starting = Some(group);
    }
    if is_hidden(index) {
      continue;
    }
    if let Some(group) = starting.take() {
      if !rows.is_empty() {
        rows.push(separator_row(&style));
        before = Before::Nothing;
      }
      if !group.is_empty() {
        rows.push(group_label_row(&style, &group));
        before = Before::GroupLabel;
      }
    }
    let gap = match before {
      Before::Nothing => 0.0,
      Before::GroupLabel => style.layout.group_gap.unwrap_or(style.layout.gap),
      Before::Option => style.layout.gap,
    };
    if gap > 0.0 {
      rows.push(gap_row(gap));
    }
    positions[index] = Some(rows.len());
    rows.push(option_row(state, &style, index, label, edges(index), false, measure));
    before = Before::Option;
  }
  // A list as wide as its longest option: each option as wide as what it holds, with the room of a mark, in the
  // menu's own padding and border. Of every option, shown or not: the list keeps its width while it is typed in.
  let fitted = style.menu_fits_options.then(|| {
    let options = labels
      .iter()
      .enumerate()
      .map(|(index, label)| option_row(state, &style, index, label, Edges::default(), true, measure))
      .collect();
    let probe = Node::column(0.0, Alignment::Start, options).apply_select_part(&style.menu);
    measure(&probe).size.width.ceil()
  });
  // What the list says of itself, after its options: that it has none, or that more are loading.
  if let Some(status) = state.status() {
    let mut row = Node::row(0.0, Alignment::Center, vec![status.into_node()]).width(Dimension::Pct(100.0));
    row.set_tag_name("SelectStatus");
    rows.push(row);
  }

  // The menu's padding goes on the scrolled list, so it scrolls with the
  // options like CSS padding on a scroll container.
  let mut menu_part = style.menu.clone();
  let mut list = Node::column(0.0, Alignment::Start, rows).width(Dimension::Pct(100.0));
  if let Some(padding) = menu_part.padding.take() {
    list = list.padding_custom(padding);
  }
  let width = fitted
    .unwrap_or(bounds.width)
    .max(style.min_menu_width)
    .min(viewport.width.max(0.0));
  let mut scrolled = crate::node::dsl::scroll_vertical(list).with_scroll_state(state.menu_scroll());
  if let Some(scrollbar) = &style.menu_scrollbar {
    scrolled = scrolled.scrollbar(scrollbar.clone());
  }
  let searched = search.is_some();
  let mut menu = match search {
    None => scrolled
      .apply_select_part(&menu_part)
      .width(Dimension::Px(width))
      .max_height(Dimension::Px(style.max_menu_height)),
    // The search row stays over the options, which scroll under it in what is left of the list's height: the panel
    // is the two, one under another.
    Some(row) => {
      let row = row.into_node().width(Dimension::Pct(100.0)).flex_shrink(0.0);
      let panel = |row: Node, options: Node| {
        Node::column(0.0, Alignment::Start, vec![row, options])
          .apply_select_part(&menu_part)
          .width(Dimension::Px(width))
      };
      let taken = measure(&panel(
        row.clone_for_reuse(),
        Node::column(0.0, Alignment::Start, Vec::new()),
      ))
      .size
      .height;
      let left = (style.max_menu_height - taken).max(0.0);
      let options = scrolled.width(Dimension::Pct(100.0)).max_height(Dimension::Px(left));
      panel(row, options)
    }
  };
  menu.set_tag_name("SelectMenu");
  menu.set_synthetic_role(SyntheticNodeRole::SelectMenu);
  // To what reads the tree, a listbox, which says which of its options the keys are on.
  NodeUpdate::describe(&mut menu, Arc::from("a11y_role"), Arc::from("listbox"));
  if let Some(label) = state.highlighted().and_then(|index| labels.get(index)) {
    NodeUpdate::describe(&mut menu, Arc::from("a11y_activedescendant"), label.clone());
  }

  let measured = measure(&menu);
  // What scrolls, and how far under the list's top it is: the list itself, or what is under its search row.
  let (scroller, scroller_top) = match measured.children.get(1).filter(|_| searched) {
    Some(options) => (&*options.result, options.offset.y),
    None => (&measured, 0.0),
  };
  let row_of = |index: usize| positions.get(index).copied().flatten();
  if let Some(index) = state.take_reveal()
    && let Some((start, end)) = row_of(index).and_then(|row| option_extent(scroller, row))
  {
    state.menu_scroll().reveal_y_pending(start, end);
  }

  let overlay_size = Size::new(width, measured.size.height);
  let placement = resolve_overlay_collision(
    Placement::BottomStart,
    bounds,
    overlay_size,
    viewport,
    0.0,
    style.menu_gap,
    CollisionStrategy::FlipThenClamp,
  );
  let (x, y) = overlay_position(bounds, overlay_size, placement, 0.0, style.menu_gap);
  let (x, y) = clamp_overlay_position(x, y, overlay_size, viewport);
  // What it plays as it opens and as it closes, by the side it opened on: under the trigger, or flipped over it.
  let side = match crate::ui::tip::side_of(placement) {
    crate::ui::TooltipSide::Top => 1,
    _ => 0,
  };
  let motion = &style.menu_motion[side];
  if let Some(enter) = &motion.enter {
    NodeUpdate::animation(&mut menu, enter.clone());
  }
  if let Some(exit) = &motion.exit {
    NodeUpdate::exit_animation(&mut menu, exit.clone());
  }
  let (tip, tip_at) = match state.option_tip(now, crate::ui::TOOLTIP_DELAY) {
    OptionTip::None => (None, None),
    OptionTip::Waits(at) => (None, Some(at)),
    OptionTip::Shown(index, text) => {
      // The row as the list shows it: where it is in what scrolls, less how far that is scrolled.
      let list_top = scroller_top + scroller.children.first().map_or(0.0, |list| list.offset.y);
      let scrolled = state.menu_scroll().scroll_y();
      let row = row_of(index)
        .and_then(|row| option_extent(scroller, row))
        .map(|(start, end)| (y + list_top + start - scrolled, y + list_top + end - scrolled))
        // A row scrolled out of the list has no tooltip beside it.
        .filter(|(top, bottom)| *bottom > y + scroller_top && *top < y + overlay_size.height);
      let tip = row.map(|(top, bottom)| {
        let theme = theme
          .cloned()
          .or_else(|| style.theme.clone())
          .unwrap_or_else(crate::ui::theme::current_theme);
        let beside = ElementRect {
          x,
          y: top,
          relative_x: x,
          relative_y: top,
          width,
          height: bottom - top,
        };
        option_tip(&text, beside, viewport, &theme, measure)
      });
      (tip, None)
    }
  };
  SelectLayers {
    menu: menu.absolute_positioned(x, y, Some(Dimension::Px(width)), None),
    tip,
    tip_at,
  }
}

/// The tooltip of an option, beside the list and level with the option's row: `beside` is the list's box across
/// and the row's box down. At the list's end side, or at its start side where there is no room; moved along the
/// list's side to stay in the window, its arrow still on the row.
fn option_tip(
  text: &str,
  beside: ElementRect,
  viewport: Size,
  theme: &Theme,
  measure: &mut dyn FnMut(&Node) -> LayoutResult,
) -> Node {
  let tooltip = |text: &str, placement: Placement| crate::ui::Tooltip::new(text).placement(placement);
  let boxed =
    |placement: Placement, multiline: bool, aim: f32| tooltip(text, placement).boxed(theme, multiline, aim).into_node();
  // A text that wraps is taller than one line of it: the box is then the one of a text of several lines.
  let one_line = measure(&tooltip("x", Placement::Right).boxed(theme, false, 0.0).into_node())
    .size
    .height;
  let mut tip = boxed(Placement::Right, false, 0.0);
  let mut size = measure(&tip).size;
  let multiline = size.height > one_line + 0.5;
  if multiline {
    tip = boxed(Placement::Right, true, 0.0);
    size = measure(&tip).size;
  }
  let placement = resolve_overlay_collision(
    Placement::Right,
    beside,
    size,
    viewport,
    0.0,
    0.0,
    CollisionStrategy::FlipThenClamp,
  );
  let (x, y) = overlay_position(beside, size, placement, 0.0, 0.0);
  let (x, y) = clamp_overlay_position(x, y, size, viewport);
  // How far the row's middle is from the box's, where the box was moved to stay in the window: the arrow goes
  // there, and no further than the box reaches.
  let reach = (size.height / 2.0 - TIP_ARROW_INSET).max(0.0);
  let aim = (beside.y + beside.height / 2.0 - (y + size.height / 2.0)).clamp(-reach, reach);
  if placement != Placement::Right || aim != 0.0 {
    tip = boxed(placement, multiline, aim);
  }
  // It takes no pointer: what it covers is pointed at through it, and the pointer does not leave the option for it.
  let mut tip = tip
    .hit_test(HitTestBehavior::None)
    .absolute_positioned(x, y, None, None);
  tip.set_tag_name("SelectOptionTooltip");
  tip
}

/// Whether an option is the first or the last row of its list: its corners there are the list's.
#[derive(Clone, Copy, Default)]
struct Edges {
  first: bool,
  last: bool,
}

/// What stands over a row of the list.
#[derive(Clone, Copy)]
enum Before {
  /// The list's start, or a separator, which has its own room around it.
  Nothing,
  GroupLabel,
  Option,
}

/// The room between two options, or between a group's label and its first option: a row of its own, which no
/// pointer highlights.
fn gap_row(gap: f32) -> Node {
  let mut row = Node::row(0.0, Alignment::Start, Vec::new())
    .width(Dimension::Pct(100.0))
    .height(Dimension::Px(gap))
    .flex_shrink(0.0);
  row.set_tag_name("SelectOptionGap");
  row
}

/// The vertical extent of row `index` of what `scroller`, the list's scroll container, scrolls.
fn option_extent(scroller: &LayoutResult, index: usize) -> Option<(f32, f32)> {
  let list = scroller.children.first()?;
  let row = list.result.children.get(index)?;
  Some((row.offset.y, row.offset.y + row.result.size.height))
}

/// The line above a group that is not the first row of the menu.
fn separator_row(style: &SelectStyle) -> Node {
  let mut part = style.separator.clone();
  let thickness = part.min_height.take().unwrap_or(1.0);
  let padding = part.padding.take();
  let line_color = part.background.take();
  let mut line = Node::row(0.0, Alignment::Start, Vec::new())
    .width(Dimension::Pct(100.0))
    .height(Dimension::Px(thickness));
  if let Some(color) = line_color {
    line = line.background(color);
  }
  let mut row = Node::row(0.0, Alignment::Start, vec![line])
    .width(Dimension::Pct(100.0))
    .apply_select_part(&part);
  if let Some(padding) = padding {
    row = row.padding_custom(padding);
  }
  row.set_tag_name("SelectSeparator");
  row
}

/// The label over a group.
fn group_label_row(style: &SelectStyle, label: &str) -> Node {
  let part = &style.group_label;
  let text = part
    .text_node(label)
    .text_wrap(false)
    .text_overflow(TextOverflow::Elipsis)
    .min_width(0.0)
    .flex(1.0);
  let mut row = Node::row(0.0, Alignment::Center, vec![text])
    .width(Dimension::Pct(100.0))
    .apply_select_part(part);
  row.set_tag_name("SelectGroupLabel");
  row
}

fn option_row(
  state: &SelectState,
  style: &SelectStyle,
  index: usize,
  label: &str,
  edges: Edges,
  // The row as wide as what it holds and with the room of a mark, to be measured: not one of the menu's rows.
  probe: bool,
  measure: &mut dyn FnMut(&Node) -> LayoutResult,
) -> Node {
  let option = SelectOptionState {
    hovered: false,
    highlighted: state.highlighted() == Some(index),
    selected: state.is_selected(index),
    disabled: state.is_disabled(index),
    faded: state.is_faded(index),
  };
  let mut part = style.resolved_option(option);
  apply_select_menu_edge_radius(&mut part, &style.menu, edges);

  let adornment = SelectAdornmentState {
    selected: option.selected,
    highlighted: option.highlighted && !option.disabled,
    disabled: option.disabled,
    in_field: false,
    text_color: part.text_color.clone(),
  };
  let more = state.more(index);
  let (leading, trailing) = state.adornments(index);
  let [leading, trailing] =
    [leading, trailing].map(|build| build.map(|build| build(&adornment).into_node().flex_shrink(0.0)));
  // The option's icon by its name, in the recipe's look, where it has no element of its own before its label.
  let leading = leading.or_else(|| {
    let name = more.as_ref()?.icon.as_ref()?;
    let theme = style.theme.clone().unwrap_or_else(crate::ui::theme::current_theme);
    let icon = style.layout.icon.build(name, part.text_color.as_ref(), &theme)?;
    Some(icon.flex_shrink(0.0))
  });
  // The hint goes at the end, after the trailing element, in its own style over the row's.
  let hint = state.hint(index).map(|hint| {
    let mut hint_part = part.clone();
    hint_part.merge_from(&style.option_hint);
    hint_part.text_node(&hint).text_wrap(false).flex_shrink(0.0)
  });
  let trailing = match (trailing, hint) {
    (Some(element), Some(hint)) => {
      Some(Node::row(style.option_adornment_gap, Alignment::Center, vec![element, hint]).flex_shrink(0.0))
    }
    (element, hint) => element.or(hint),
  };
  let slots = [leading, trailing];
  let mut text = part.label_node(label, state.option_type(index).as_ref());
  // The label and the second line of an option whose tooltip shows only while one of them is cut are referred to:
  // as the list lays them out, not as a row measured for its natural width, which is whole.
  let tip_lines = state.tip_lines(index).filter(|_| !probe);
  if let Some(lines) = &tip_lines {
    text = text.ref_element(lines.label.clone());
  }
  // The suffix follows the label and stays whole, in its own style over the row's.
  let suffix = more.as_ref().and_then(|more| more.suffix.as_ref()).map(|suffix| {
    let mut suffix_part = part.clone();
    suffix_part.merge_from(&style.layout.suffix);
    suffix_part.text_node(suffix).text_wrap(false).flex_shrink(0.0)
  });
  let lines = OptionLines {
    label: text,
    suffix,
    detail: state.detail(index),
    detail_ref: tip_lines.map(|lines| lines.detail),
    detail_type: more.and_then(|more| more.detail_type),
    overflows: state.overflows(index),
  };
  let content = option_content(&part, style, lines, slots, !probe, measure);
  let multiple = state.multiple();
  // A slot keeps the labels in line where the mark is before them. After them, in a single-select, only the chosen
  // row needs it: the others' labels may run to the row's end.
  let slot_kept =
    probe || !matches!(style.checkmark_position, SelectCheckmarkPosition::Trailing) || multiple || option.selected;
  let (gap, children) = if style.shows_checkmark(multiple) && slot_kept {
    let slot = checkmark_slot(style, &part, option.selected);
    let children = match style.checkmark_position {
      SelectCheckmarkPosition::Leading => vec![slot, content],
      SelectCheckmarkPosition::Trailing => vec![content, slot],
    };
    (style.checkmark_gap, children)
  } else {
    (SpacingValue::from(0.0), vec![content])
  };

  let mut row = Node::row(gap, Alignment::Center, children).apply_select_part(&part);
  if probe {
    return row;
  }
  row = row.width(Dimension::Pct(100.0));
  if part.min_height.is_none() {
    row = row.min_height(SELECT_OPTION_ROW_HEIGHT);
  }
  row.set_tag_name("SelectOption");
  let yes_no = |on: bool| Arc::from(if on { "true" } else { "false" });
  NodeUpdate::describe(&mut row, Arc::from("a11y_role"), Arc::from("option"));
  NodeUpdate::describe(&mut row, Arc::from("a11y_name"), Arc::from(label));
  NodeUpdate::describe(&mut row, Arc::from("a11y_selected"), yes_no(option.selected));
  // An option that says more in a tooltip is described by it to what reads the tree, and shows it beside the
  // list while the pointer rests on it: one that cannot be chosen too.
  if let Some(tooltip) = state.tooltip(index) {
    NodeUpdate::describe(&mut row, Arc::from("a11y_description"), tooltip);
    let (came, left) = (state.clone(), state.clone());
    NodeUpdate::on_mouse_enter(&mut row, move || came.point_at(index));
    NodeUpdate::on_mouse_leave(&mut row, move || left.point_away(index));
  }
  if option.disabled {
    NodeUpdate::describe(&mut row, Arc::from("a11y_disabled"), yes_no(true));
    return row;
  }

  let commit_state = state.clone();
  row
    .events
    .on_mouse_down
    .push(EventHandler::new(move |event: &MouseEvent| {
      if event.button == MouseButton::Left {
        commit_state.commit(index);
      }
    }));
  let hovered = style.resolved_option(SelectOptionState {
    hovered: true,
    ..option
  });
  // Its fill changes under the pointer and the keys as the recipe's transitions say.
  for transition in &style.option_transitions {
    row.push_transition(transition.clone());
  }
  row.hovered_style(hover_style(&hovered))
}

/// The lines of an option: its label, what follows it, and its detail line.
struct OptionLines {
  /// The label's text, in the type of the row or of the option's own.
  label: Node,
  /// The option's suffix, in its style: it follows the label and keeps its width.
  suffix: Option<Node>,
  detail: Option<Arc<str>>,
  /// What refers to the detail line, where the option's tooltip shows only while a line of it is cut.
  detail_ref: Option<crate::core::ElementRef>,
  /// Where the label and the detail line give way with an ellipsis.
  overflows: (TextOverflow, TextOverflow),
  /// The type of the option's own its detail line is drawn in, over that of every detail line.
  detail_type: Option<crate::node::select_style::OptionType>,
}

/// An option's content: the label between its leading and trailing elements,
/// and the detail line under the label when the option has one.
///
/// The elements are centred on the label's line. Beside a detail line that
/// takes two rows: the elements with the label, then the detail between
/// spacers as wide as the elements, which `measure` sizes, so the detail
/// starts and ends where the label does. Where the style centres them
/// (`OptionLayout::elements_centered`), they stand in the middle of the two
/// lines, which are one under another between them.
fn option_content(
  part: &SelectPartStyle,
  style: &SelectStyle,
  lines: OptionLines,
  [leading, trailing]: [Option<Node>; 2],
  // Whether the text takes the room of its row; a row measured for its natural width does not grow.
  grows: bool,
  measure: &mut dyn FnMut(&Node) -> LayoutResult,
) -> Node {
  let grow = |node: Node| if grows { node.flex(1.0) } else { node };
  let full = |node: Node| if grows { node.width(Dimension::Pct(100.0)) } else { node };
  let line = |node: Node, overflow: TextOverflow| node.text_wrap(false).text_overflow(overflow).min_width(0.0);
  let (label_overflow, detail_overflow) = lines.overflows;
  let layout = &style.layout;
  // The label gives way before its suffix, which follows it: the room the two leave is after them.
  let label = match lines.suffix {
    Some(suffix) => Node::row(
      layout.suffix_gap,
      Alignment::Center,
      vec![line(lines.label, label_overflow).flex_shrink(1.0), suffix],
    )
    .min_width(0.0),
    None => line(lines.label, label_overflow),
  };
  let detail = lines.detail.map(|detail| {
    let mut detail_part = part.clone();
    detail_part.merge_from(&style.option_detail);
    let node = line(
      detail_part.label_node(&detail, lines.detail_type.as_ref()),
      detail_overflow,
    );
    match lines.detail_ref {
      Some(detail_ref) => node.ref_element(detail_ref),
      None => node,
    }
  });
  let adorned = leading.is_some() || trailing.is_some();
  let gap = style.option_adornment_gap;
  let around = |before: Option<Node>, text: Node, after: Option<Node>, align: Alignment| {
    let children = before.into_iter().chain([grow(text)]).chain(after).collect();
    Node::row(gap, align, children)
  };
  let two_lines =
    |label: Node, detail: Node| Node::column(layout.detail_gap, Alignment::Start, vec![full(label), full(detail)]);

  match (detail, adorned) {
    (None, false) => grow(label),
    (None, true) => grow(around(leading, label, trailing, Alignment::Center).min_width(0.0)),
    (Some(detail), false) => grow(two_lines(label, detail).min_width(0.0)),
    // In the middle of the row: beside the two lines, which stand one under another between them.
    (Some(detail), true) if layout.elements_centered => {
      let lines = two_lines(label, detail).min_width(0.0);
      grow(around(leading, lines, trailing, Alignment::Center).min_width(0.0))
    }
    (Some(detail), true) => {
      let mut spacer = |slot: &Option<Node>| {
        slot.as_ref().map(|element| {
          Node::row(0.0, Alignment::Start, Vec::new())
            .width(Dimension::Px(measure(element).size.width))
            .flex_shrink(0.0)
        })
      };
      let (before, after) = (spacer(&leading), spacer(&trailing));
      grow(
        Node::column(
          layout.detail_gap,
          Alignment::Start,
          vec![
            full(around(leading, label, trailing, Alignment::Center)),
            full(around(before, detail, after, Alignment::Start)),
          ],
        )
        .min_width(0.0),
      )
    }
  }
}

/// The checkmark slot every option reserves, so labels line up whether or not
/// the option is selected.
fn checkmark_slot(style: &SelectStyle, part: &SelectPartStyle, selected: bool) -> Node {
  let mark = if selected {
    Some(&style.checkmark)
  } else {
    style.checkmark_unchecked.as_ref()
  };
  let icon = mark.map(|mark| {
    mark.build(
      part.text_style(),
      style.checkmark_size,
      style.checkmark_color.as_ref().or(part.text_color.as_ref()),
    )
  });
  let justify = match style.checkmark_position {
    SelectCheckmarkPosition::Leading => Justify::Start,
    SelectCheckmarkPosition::Trailing => Justify::End,
  };
  Node::row(0.0, Alignment::Center, icon.into_iter().collect())
    .justify(justify)
    .width(Dimension::Px(style.checkmark_slot_width()))
    .flex_shrink(0.0)
}

/// The pointer-hover paint of a row: fill, border and box shadow.
fn hover_style(hovered: &SelectPartStyle) -> Style {
  let mut style = Style::new();
  if let Some(background) = &hovered.background {
    style = style.background(background.clone());
  }
  if let Some(border) = &hovered.border {
    style = style.border_custom(border.clone());
  }
  if let Some(shadow) = &hovered.box_shadow {
    style = style.box_shadow(shadow.clone());
  }
  style
}

fn apply_select_menu_edge_radius(part: &mut SelectPartStyle, menu: &SelectPartStyle, edges: Edges) {
  if part.border_radius.is_some() {
    return;
  }
  let Some(menu_radius) = menu.border_radius else {
    return;
  };
  let zero = RadiusValue::Px(0.0);
  let Edges { first, last } = edges;
  part.border_radius = Some(ThemedBorderRadius::new(
    if first { menu_radius.top_left } else { zero },
    if first { menu_radius.top_right } else { zero },
    if last { menu_radius.bottom_right } else { zero },
    if last { menu_radius.bottom_left } else { zero },
  ));
}

/// A key press on the focused element, as the select defaults read it.
#[derive(Clone, Copy)]
pub(super) struct SelectKey<'a> {
  pub(super) key: &'a str,
  pub(super) code: &'a str,
  pub(super) alt: bool,
  pub(super) ctrl: bool,
  pub(super) meta: bool,
}

impl SelectKey<'_> {
  fn is(&self, name: &str) -> bool {
    self.key == name || self.code == name
  }

  /// The character a printable key types, for type-ahead.
  fn typed_char(&self) -> Option<char> {
    if self.ctrl || self.alt || self.meta {
      return None;
    }
    let mut chars = self.key.chars();
    let ch = chars.next()?;
    (chars.next().is_none() && !ch.is_control()).then_some(ch)
  }
}

/// The search row of an open list that has the focus the list gave it.
#[derive(Clone, Copy)]
pub(super) struct SearchFocus {
  /// The select whose list it is.
  select: NodeId,
  /// The row's text input, which has the focus.
  input: NodeId,
  /// What had the focus as the list opened, which has it again as the list closes: the select, most often.
  back: Option<FocusTarget>,
}

impl Tree {
  /// What the focus goes back to in this pass from the search row of a list that is open no more: what had it as
  /// the list opened, or the select. `None` while the list is open, and where the focus left the row by itself: a
  /// press outside that went on to what it landed on, Tab.
  pub(super) fn closed_select_search(&mut self) -> Option<FocusTarget> {
    let held = self.select_search?;
    if self.select_searches.iter().any(|(select, _)| *select == held.select) {
      return None;
    }
    self.select_search = None;
    if self.focused_node != Some(held.input) {
      return None;
    }
    Some(self.select_search_back(held))
  }

  /// What the focus goes back to from the search row `held`: what had it as the list opened, where that is still
  /// in the tree, else the select.
  fn select_search_back(&self, held: SearchFocus) -> FocusTarget {
    let select = FocusTarget {
      input_id: held.select,
      event_id: held.select,
    };
    let in_tree = |back: &FocusTarget| {
      self
        .root
        .as_ref()
        .is_some_and(|root| super::find_path_by_id(root, back.input_id).is_some())
    };
    held.back.filter(in_tree).unwrap_or(select)
  }

  /// Moves the focus for the lists with a search row: back to `back` from a row whose list closed in this pass,
  /// and into the row of a list that opened in it, or whose select has the focus. The row keeps it while the list
  /// is open.
  pub(super) fn sync_select_search_focus(&mut self, back: Option<FocusTarget>) {
    if let Some(back) = back {
      // Let go of by the list as it began to leave, or still on a node that is gone.
      if self.focused_node.is_some() {
        self.blur_focus();
      }
      self.focus_node(back);
    }
    for (select, input) in self.select_searches.clone() {
      let Some(target) = self
        .root
        .as_ref()
        .and_then(|root| super::focus_target_of_ref(root, &input))
      else {
        continue;
      };
      let opened = self.select_searches_opened.contains(&select);
      let had = self
        .focused_node
        .zip(self.focused_event_node)
        .map(|(input_id, event_id)| FocusTarget { input_id, event_id });
      if self.focused_node == Some(target.input_id) {
        // In the row already, by a press on it: its keys are the list's from now.
        if !self.select_search.is_some_and(|held| held.input == target.input_id) {
          self.select_search = Some(SearchFocus {
            select,
            input: target.input_id,
            back: None,
          });
        }
      } else if opened || self.focused_node == Some(select) {
        self.focus_node(target);
        if self.focused_node == Some(target.input_id) {
          self.select_search = Some(SearchFocus {
            select,
            input: target.input_id,
            back: had,
          });
        }
      }
    }
    self.select_searches_opened.clear();
  }

  /// A key pressed while the search row of an open list has the focus: Down and Up move the highlight, Enter
  /// chooses the highlighted option, Escape closes the list, and Tab closes it and is not taken, so that it goes
  /// on from the select. The other keys are the row's text input's. `None` where no such row has the focus.
  fn dispatch_select_search_key(&mut self, key: SelectKey<'_>) -> Option<bool> {
    let held = self
      .select_search
      .filter(|held| self.focused_node == Some(held.input))?;
    let state = match find_node_by_id(self.root.as_ref()?, held.select)?.node_kind() {
      NodeKind::Select { state } => state.clone(),
      _ => return None,
    };
    if !state.is_open() {
      return None;
    }
    if key.is("Tab") {
      state.set_open(false);
      self.select_search = None;
      // Tab goes on from the select, as it does from a list with no search row: from what had the focus as the
      // list opened, where the select takes none.
      self.focus_node(self.select_search_back(held));
      if self.focused_node == Some(held.input) {
        self.blur_focus();
      }
      self.needs_redraw = true;
      return Some(false);
    }
    // A key of a shortcut or of a composition is the input's.
    if key.ctrl || key.meta || self.is_composing() {
      return Some(false);
    }
    if key.is("Escape") || (key.is("ArrowUp") && key.alt) {
      state.set_open(false);
    } else if key.is("ArrowDown") {
      state.move_highlight(1);
    } else if key.is("ArrowUp") {
      state.move_highlight(-1);
    } else if key.is("Enter") {
      state.activate();
    } else {
      return Some(false);
    }
    Some(true)
  }

  /// Keyboard defaults of a focused select. Closed: ArrowDown, ArrowUp
  /// (with or without Alt), Enter and Space open it with the selected option
  /// highlighted. Open: arrows move the highlight over enabled options,
  /// Home/End jump to the first/last one, typing jumps by label prefix, Enter
  /// or Space commits, and Escape or Tab close without a change. Focus stays
  /// on the select throughout, but for Tab, which goes on from it as it does
  /// from a closed select, as Tab in an open menu goes on from its trigger.
  pub(super) fn dispatch_select_key(&mut self, key: SelectKey<'_>) -> bool {
    if let Some(taken) = self.dispatch_select_search_key(key) {
      return taken;
    }
    let Some(focused) = self.focused_node else {
      return false;
    };
    let Some(root) = &self.root else {
      return false;
    };
    let Some(node) = find_node_by_id(root, focused) else {
      return false;
    };
    let NodeKind::Select { state } = node.node_kind() else {
      return false;
    };
    if state.is_open() && key.is("Tab") {
      // Closed, and the Tab is not taken: it goes on from the select, which is drawn closed whether or not it
      // moves the focus.
      state.set_open(false);
      self.needs_redraw = true;
      return false;
    }
    if state.is_open() {
      handle_open_select_key(state, key)
    } else {
      handle_closed_select_key(state, key)
    }
  }
}

fn handle_closed_select_key(state: &SelectState, key: SelectKey<'_>) -> bool {
  let opens = key.is("ArrowDown") || key.is("ArrowUp") || key.is("Enter") || key.key == " " || key.code == "Space";
  if opens {
    state.open_with_highlight();
  }
  opens
}

fn handle_open_select_key(state: &SelectState, key: SelectKey<'_>) -> bool {
  let now = Instant::now();
  if key.is("Escape") {
    state.set_open(false);
  } else if key.is("ArrowDown") {
    state.move_highlight(1);
  } else if key.is("ArrowUp") {
    state.move_highlight(-1);
  } else if key.is("Home") {
    state.highlight_edge(false);
  } else if key.is("End") {
    state.highlight_edge(true);
  } else if key.is("Enter") {
    state.activate();
  } else if key.key == " " || key.code == "Space" {
    if state.is_typing_ahead(now) {
      state.type_ahead(' ', now);
    } else {
      state.activate();
    }
  } else if let Some(ch) = key.typed_char() {
    state.type_ahead(ch, now);
  } else {
    return false;
  }
  true
}
