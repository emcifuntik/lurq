//! A styled text input's spans as the per-range text styles of a decorated
//! input layout, each mark's look taken from the theme's text marks, the
//! kinds of its paragraphs as the format each paragraph is laid out in, and
//! its objects as boxes in its rows.
use std::{ops::Range, sync::Arc};

use super::LayoutEngine;
use crate::{
  app::glyph_engine::input_tokens::{
    CellFormat, ParagraphBand, ParagraphFormat, ParagraphFrame, ParagraphMark, TextLines, TokenChip, TokenStyle,
  },
  components::{
    Container, InlineObject, ParagraphHeader, ParagraphKind, ParagraphMarker, ParagraphStyles, StyledSpan,
    styled_text::{InputBlock, Placed, paragraph_of, paragraph_ranges},
  },
  layout::{Size, text_style::TextStyle},
  node::node_kind::TextInputState,
};

/// How wide a space of a sentence is, in ems of its type: what the room beside a box makes up to the theme's gap
/// (as a document's paragraph counted it).
const SPACE_EM: f32 = if cfg!(target_vendor = "apple") { 0.205 } else { 0.27 };

impl LayoutEngine {
  /// What a styled input draws: its text (with a composition in progress),
  /// a style per span, and a format per paragraph where it has kinds of
  /// paragraphs. `None` for a plain input, a masked one, and an empty one
  /// showing its placeholder.
  ///
  /// The character of each object the input shows has a style of its own,
  /// a box of the size `sizes` gives for it, in the order of the text: one
  /// with no size yet is a square of its line.
  ///
  /// A link is laid out as it is at rest: the look of its state is painted over that
  /// ([`LayoutEngine::input_link_ink`]).
  pub(super) fn styled_input_styles(
    &self,
    state: &TextInputState,
    base: &TextStyle,
    sizes: &[Option<Size>],
  ) -> Option<(Arc<str>, Vec<TokenStyle>, Vec<ParagraphFormat>)> {
    let objects = state.shown_objects().unwrap_or_default();
    let own_marks = state.text_marks();
    // Kinds of paragraphs are drawn where the lines wrap and are not justified: there an empty input is laid out
    // as its first paragraph too, for its placeholder to stand in it.
    let kinds_drawn = state.wraps_lines() && base.text_align != crate::layout::text_style::TextAlign::Justified;
    let (text, spans) = state.styled_display(kinds_drawn)?;
    let marks = own_marks.unwrap_or_else(|| self.text_marks.borrow().clone());
    let palette = self.palette.borrow();
    // The look each link has of its own, where the input was given looks: by the bytes of the link.
    let looks = state.link_looks();
    let links = if looks.is_empty() {
      Vec::new()
    } else {
      let links = crate::components::styled_text::link_ranges(&spans);
      let matched = crate::components::styled_text::looks_of(&links, &looks);
      links
        .into_iter()
        .zip(matched)
        .filter_map(|((range, ..), look)| Some((range, look?)))
        .collect()
    };
    // A link of a text that is typed in is kept on a row where it fits, as a document keeps its links by the
    // joiners it puts in them: the text typed in has no byte it does not say, so its layout is told.
    let kept_whole: Vec<Range<usize>> = if state.is_document() {
      Vec::new()
    } else {
      crate::components::styled_text::link_ranges(&spans)
        .into_iter()
        .map(|(range, ..)| range)
        .collect()
    };
    let token = |range: Range<usize>, span: &StyledSpan, base: &TextStyle| {
      let look = links
        .iter()
        .find(|(link, _)| link.start <= range.start && range.start < link.end)
        .map(|(_, look)| *look);
      // What the underline has of its own, where the link's style says it.
      let mut under = None;
      let resolved = match look {
        // A link in a look of its own is drawn over what its other marks make of the paragraph's type, in
        // place of the theme's mark of a link; one shown as text is its other marks alone.
        Some(look) if look.as_text || look.style.is_some() => {
          let mut plain = span.style.clone();
          plain.link = None;
          let mut resolved = marks.resolve(&plain, base, &palette);
          if let Some(style) = &look.style {
            // An input draws its lines itself: the style's own are told to it, the underline with its look.
            let (kept, through) = (resolved.text.underline.take(), resolved.text.strikethrough.take());
            resolved.text = style.resolve(&palette).apply(&resolved.text);
            under = resolved.text.underline.take();
            resolved.underline |= under.is_some();
            resolved.strikethrough |= resolved.text.strikethrough.take().is_some();
            (resolved.text.underline, resolved.text.strikethrough) = (kept, through);
          }
          resolved
        }
        _ => marks.resolve(&span.style, base, &palette),
      };
      // The box of code, of a key or of a tag stands the theme's gap from a word a space parts it from: the
      // space stays the sentence's, and the box's room makes up what it lacks. Between two boxes a space apart
      // only the first one's room is wider.
      let mut chip = TokenChip {
        height: resolved.height,
        border: resolved.border,
        whole: kept_whole
          .iter()
          .position(|link| link.start <= range.start && range.start < link.end)
          .and_then(|link| u32::try_from(link).ok()),
        ..TokenChip::default()
      };
      let mut padding = resolved.padding;
      if let Some(gap) = marks.box_gap
        && span.style.code
        && resolved.fill.is_some()
        && resolved.padding > 0.0
      {
        let extra = (gap - SPACE_EM * base.font_size).max(0.0);
        let boxed_before = spans
          .iter()
          .any(|other| other.style.code && other.range.end + 1 == range.start);
        let before = text.get(..range.start).is_some_and(|before| before.ends_with(' ')) && !boxed_before;
        let after = text.get(range.end..).is_some_and(|after| after.starts_with(' '));
        let margin = (if before { extra } else { 0.0 }, if after { extra } else { 0.0 });
        padding = resolved.padding + margin.0;
        chip.padding_end = Some(resolved.padding + margin.1);
        chip.margin = margin;
      }
      TokenStyle {
        range,
        text: resolved.text,
        padding,
        fill: resolved.fill,
        lines: TextLines {
          underline: resolved.underline,
          strikethrough: resolved.strikethrough,
          under,
        },
        chip,
      }
    };
    // What a document shows after a link's words, each run in its style over the type of its paragraph.
    let run = |range: &Range<usize>, style: &crate::app::theme::MarkdownInlineStyle, base: &TextStyle| {
      let mut shown = style.resolve(&palette).apply(base);
      let (under, through) = (shown.underline.take(), shown.strikethrough.take());
      TokenStyle {
        range: range.clone(),
        text: shown,
        padding: 0.0,
        fill: None,
        lines: TextLines {
          underline: under.is_some(),
          strikethrough: through.is_some(),
          under,
        },
        chip: TokenChip::default(),
      }
    };
    let runs: Vec<&(Range<usize>, crate::app::theme::MarkdownInlineStyle)> = looks
      .iter()
      .flat_map(|look| look.runs.iter())
      .filter(|(range, _)| range.start < range.end && text.get(range.clone()).is_some())
      .collect();
    let Some((kinds, looks)) = state.paragraph_display().filter(|_| kinds_drawn) else {
      let mut styles: Vec<TokenStyle> = spans.iter().map(|span| token(span.range.clone(), span, base)).collect();
      if !runs.is_empty() {
        styles.extend(runs.iter().map(|(range, style)| run(range, style, base)));
        styles.sort_by_key(|style| style.range.start);
      }
      return Some((text, with_objects(styles, &objects, sizes, |_| base), Vec::new()));
    };
    let ranges = paragraph_ranges(&text);
    // The runs drawn as blocks of their own, where they are still what the input was built with.
    let blocks = state.blocks();
    let blocks: Vec<&InputBlock> = blocks.iter().filter(|block| block.holds(&kinds)).collect();
    let mut formats = self.paragraph_formats(&kinds, &looks, base, ranges.len(), &blocks, state.folds_details());
    // A node stands over the box a paragraph draws before its text, where the input was given one.
    for (paragraph, child) in state.marker_children().iter() {
      if let Some(format) = formats.get_mut(*paragraph) {
        format.marker_child = Some(*child);
      }
    }
    // A mark is drawn over the type of the paragraph it is in: a span that runs over several is cut at each.
    let mut styles = Vec::with_capacity(spans.len());
    for span in spans.iter() {
      let first = paragraph_of(&ranges, span.range.start);
      for (index, paragraph) in ranges.iter().enumerate().skip(first) {
        if paragraph.start >= span.range.end {
          break;
        }
        let start = span.range.start.max(paragraph.start);
        let end = span.range.end.min(paragraph.end);
        if start < end {
          styles.push(token(start..end, span, &formats[index].base));
        }
      }
    }
    if !runs.is_empty() {
      styles.extend(
        runs
          .iter()
          .map(|(range, style)| run(range, style, &formats[paragraph_of(&ranges, range.start)].base)),
      );
      styles.sort_by_key(|style| style.range.start);
    }
    // The colors of a block's tokens, over the type of the line each is in, while the block's text is the one
    // they were found in. A mark's own style stands over a token's color.
    let mut colored = Vec::new();
    for block in &blocks {
      let (Some(first), Some(last)) = (ranges.get(block.paragraphs.start), ranges.get(block.paragraphs.end - 1)) else {
        continue;
      };
      if last.end - first.start != block.len {
        continue;
      }
      for (range, style) in block.tokens.iter() {
        let (from, to) = (first.start + range.start, (first.start + range.end).min(last.end));
        for (index, paragraph) in ranges.iter().enumerate().skip(paragraph_of(&ranges, from)) {
          if paragraph.start >= to {
            break;
          }
          let (start, end) = (from.max(paragraph.start), to.min(paragraph.end));
          if start >= end || block.hides(index) {
            continue;
          }
          let mut text = formats[index].base.clone();
          (text.color, text.weight, text.style) = (style.color, style.weight, style.style);
          colored.push(TokenStyle {
            range: start..end,
            text,
            padding: 0.0,
            fill: None,
            lines: TextLines::default(),
            chip: TokenChip::default(),
          });
        }
      }
    }
    if !colored.is_empty() {
      colored.retain(|token| {
        !styles
          .iter()
          .any(|style| style.range.start < token.range.end && token.range.start < style.range.end)
      });
      styles.extend(colored);
      styles.sort_by_key(|style| style.range.start);
    }
    // A box stands in the type of the paragraph it is in.
    let fits = state.document_fits();
    let mut styles = with_objects(styles, &objects, sizes, |at| &formats[paragraph_of(&ranges, at)].base);
    // In a document as wide as its text a block of code is as wide as its own lines when the width is found,
    // and then as wide as the document is.
    if fits {
      for style in &mut styles {
        style.chip.stretches = std::mem::take(&mut style.chip.fills);
      }
    }
    Some((text, styles, formats))
  }

  /// The format of each of `count` paragraphs: its kind's type over `base`
  /// with its color resolved, its indent, the room before it and its marker,
  /// a numbered item's number counted within its list. An item of a list in
  /// an item stands where the text of that item does, and a line after a line
  /// break is drawn as its paragraph, with no marker and no room before it.
  ///
  /// A paragraph in blocks ([`ParagraphKind::containers`]) is laid out as what it is in them
  /// ([`ParagraphKind::leaf`]), in the boxes the blocks are: a quote's bar, a note's fill and title, a
  /// `<details>` block's edge are drawn round all the block holds, and keep their room round it. Body text in a
  /// box is in the box's type.
  ///
  /// A paragraph of one of `blocks` is drawn in the block's look in place of its kind's: the block's first keeps
  /// the room of its header, its last shown the room of its footer, and those past its fold take none.
  fn paragraph_formats(
    &self,
    kinds: &[ParagraphKind],
    looks: &ParagraphStyles,
    base: &TextStyle,
    count: usize,
    blocks: &[&InputBlock],
    folds: bool,
  ) -> Vec<ParagraphFormat> {
    let palette = self.palette.borrow();
    let finite = |value: f32| if value.is_finite() { value.max(0.0) } else { 0.0 };
    // The band over a run or a box, in the type `text` with what the band says of its own over it.
    let band = |header: &ParagraphHeader, name: &str, text: &TextStyle| {
      let color = |color: &crate::node::TextColor| color.resolve(&palette).unwrap_or(text.color);
      let mut style = text.clone();
      if let Some(family) = &header.font_family {
        style.font_family = family.clone();
      }
      if let Some(size) = header.font_size.filter(|size| size.is_finite() && *size > 0.0) {
        style.font_size = size;
      }
      if let Some(weight) = header.weight {
        style.weight = weight;
      }
      if let Some(ink) = &header.color {
        style.color = color(ink);
      }
      style.line_height = 1.0;
      ParagraphBand {
        text: header
          .label
          .as_ref()
          .filter(|_| header.title.is_none())
          .map_or_else(|| name.into(), |label| label.of(name).into()),
        icon: header.icon.as_ref().map(|(icon, size, gap, ink)| {
          let icon_style = TextStyle {
            font_family: icon.family.clone(),
            font_size: finite(*size),
            line_height: 1.0,
            color: ink.as_ref().map_or(style.color, &color),
            ..TextStyle::default()
          };
          (icon_style, icon.glyph, finite(*gap))
        }),
        padding_y: (finite(header.padding_y.0), finite(header.padding_y.1)),
        height: finite(header.height),
        padding_x: finite(header.padding_x),
        fill: header.background.as_ref().and_then(|fill| fill.resolve(&palette)),
        line: header
          .line
          .as_ref()
          .map(|(thickness, line)| (finite(*thickness), color(line))),
        style,
      }
    };
    // The size of body text, which the type of a paragraph in a box is told against.
    let body_size = looks.body.text(base).font_size.max(f32::EPSILON);
    let mut formats: Vec<ParagraphFormat> = Vec::with_capacity(count);
    // The paragraph before, past the lines that go on it.
    let mut before: Option<(ParagraphKind, Placed)> = None;
    // The paragraph each box the one before stands in starts with, outermost first.
    let mut starts: Vec<usize> = Vec::new();
    // Of the lists the items so far stand in, at each depth of boxes (the first: in no box), from the outermost:
    // where an item's text starts, and the number of its last item where it is a numbered one.
    let mut levels: Vec<Vec<(f32, Option<u32>)>> = vec![Vec::new()];
    // The table the cells being read are of: where it starts, and how many columns and rows it has.
    let mut table = (0, 1, 1);
    // The `<details>` block that is shown closed, where the input folds what such a block holds: the depth of
    // its box and the paragraph it starts with.
    let mut folded: Option<(usize, usize)> = None;
    for index in 0..count {
      let kind = kinds.get(index).copied().unwrap_or_default();
      // A line goes on its paragraph: drawn as it is, with no marker, no band and no room before it.
      if kind.is_line()
        && let Some(last) = formats.last()
      {
        let mut line = last.clone();
        line.marker = ParagraphMark::None;
        line.header = None;
        (line.header_slot, line.footer) = (None, None);
        line.gap_before = 0.0;
        line.continues = true;
        formats.push(line);
        continue;
      }
      let placed = kind.placed();
      let (path, leaf) = (&placed.path, placed.leaf);
      // How many of its boxes go on from the paragraph before.
      let previous = before.as_ref().map(|(_, placed)| placed);
      let same = (0..path.len())
        .take_while(|level| placed.goes_on(previous, *level))
        .count();
      starts.truncate(same);
      starts.resize(path.len(), index);
      levels.truncate(same + 1);
      levels.resize(path.len() + 1, Vec::new());
      if folded.is_some_and(|(level, start)| starts.get(level) != Some(&start)) {
        folded = None;
      }
      // What a block shown closed holds takes no room; its summary is shown.
      let hidden = folded.is_some();
      if let ParagraphKind::Summary { open } = leaf
        && folded.is_none()
        && folds
        && !open
      {
        folded = Some((path.len() - 1, index));
      }
      // The boxes, and what they make of the type of what they hold and of the room between its paragraphs.
      let mut frames = Vec::with_capacity(path.len() + 1);
      let mut inner = base.clone();
      let mut held_gap: Option<f32> = None;
      for (level, block) in path.iter().enumerate() {
        let id = starts[level] * 32 + level * 2;
        let look = match *block {
          Container::Item { depth } => {
            // What an item holds stands where the item's text starts.
            let lists = &mut levels[level];
            lists.truncate(usize::from(depth) + 1);
            frames.push(ParagraphFrame {
              id,
              inset: (lists.get(usize::from(depth)).map_or(0.0, |list| list.0), 0.0),
              padding: (0.0, 0.0),
              fill: None,
              edge: None,
              bar: None,
              header: None,
            });
            continue;
          }
          Container::Quote => &looks.quote,
          Container::Note(sort) => looks.of(ParagraphKind::Note(sort)),
          Container::Details => &looks.summary,
          Container::Footnote(_) => &looks.footnote,
        };
        // A box that is no item ends the lists round it.
        levels[level].clear();
        let color = |color: &crate::node::TextColor| color.resolve(&palette).unwrap_or(inner.color);
        let edge = look
          .edge
          .as_ref()
          .map(|(width, edge)| (finite(*width), color(edge), finite(look.background_radius)))
          .filter(|(width, ..)| *width > 0.0);
        if *block == Container::Details {
          // The block's edge is round its summary and what it holds; what it holds keeps its own room in it.
          frames.push(ParagraphFrame {
            id,
            inset: (0.0, 0.0),
            padding: (0.0, 0.0),
            fill: None,
            edge,
            bar: None,
            header: None,
          });
          if level + 1 == path.len() && matches!(leaf, ParagraphKind::Summary { .. }) {
            continue;
          }
          let held = &looks.detail;
          frames.push(ParagraphFrame {
            id: id + 1,
            inset: (finite(held.indent), finite(held.indent_end)),
            padding: (finite(held.padding_top), finite(held.padding_bottom)),
            fill: None,
            edge: None,
            bar: None,
            header: None,
          });
          let mut text = held.text(&inner);
          if let Some(color) = held.color.as_ref().and_then(|color| color.resolve(&palette)) {
            text.color = color;
          }
          inner = text;
          if level < same {
            held_gap = held.item_gap.or(held_gap);
          }
          continue;
        }
        let mut text = look.text(&inner);
        if let Some(color) = look.color.as_ref().and_then(|color| color.resolve(&palette)) {
          text.color = color;
        }
        let footnote = matches!(block, Container::Footnote(_));
        frames.push(ParagraphFrame {
          id,
          inset: (finite(look.indent), finite(look.indent_end)),
          padding: if footnote {
            (0.0, 0.0)
          } else {
            (finite(look.padding_top), finite(look.padding_bottom))
          },
          fill: look
            .background
            .as_ref()
            .filter(|_| !footnote)
            .and_then(|fill| fill.resolve(&palette))
            .map(|fill| (fill, finite(look.background_radius))),
          edge: edge.filter(|_| !footnote),
          bar: match &look.marker {
            ParagraphMarker::Bar { width, color: bar } => Some((finite(*width), color(bar))),
            _ => None,
          },
          header: look
            .header
            .as_ref()
            .and_then(|header| Some(band(header, header.title.as_deref()?, &text))),
        });
        inner = text;
        if level < same {
          held_gap = look.item_gap.or(held_gap);
        }
      }
      let boxed = !path.is_empty();
      // What follows a summary in its block is under it with no room between: the block's own room is there.
      let under_summary = previous
        .is_some_and(|previous| matches!(previous.leaf, ParagraphKind::Summary { .. }) && same >= previous.path.len());
      let run = before
        .as_ref()
        .is_some_and(|(before, placed)| kind.continues(*before) && !placed.starts_block());
      let lists = &mut levels[path.len()];
      // A cell stands in its table: the engine lays the cells of a row out beside each other.
      if let ParagraphKind::Cell { column, header, align } = leaf {
        lists.clear();
        let of_table = |at: usize| {
          kinds
            .get(at)
            .is_some_and(|next| next.is_cell() && next.same_blocks(kind))
        };
        if kind.starts_table() {
          let cells = 1
            + (index + 1..count)
              .take_while(|at| of_table(*at) && !kinds[*at].starts_table())
              .count();
          let columns = (index..index + cells)
            .take_while(|at| matches!(kinds[*at].leaf(), ParagraphKind::Cell { header: true, .. }))
            .count()
            .max(1);
          table = (index, columns, cells.div_ceil(columns));
        }
        let (start, columns, rows) = table;
        let row = index.saturating_sub(start) / columns.max(1);
        let look = looks.of(leaf);
        let mut text = look.text(base);
        text.font_size *= inner.font_size / body_size;
        text.color = inner.color;
        if let Some(color) = look.color.as_ref().and_then(|color| color.resolve(&palette)) {
          text.color = color;
        }
        let said = align;
        let align = match said {
          crate::components::styled_text::CellAlign::Start | crate::components::styled_text::CellAlign::Left => {
            crate::layout::text_style::TextAlign::Left
          }
          crate::components::styled_text::CellAlign::Center => crate::layout::text_style::TextAlign::Center,
          crate::components::styled_text::CellAlign::Right => crate::layout::text_style::TextAlign::Right,
        };
        // A document that runs right to left is mirrored when it is laid out: a cell that says a side is given
        // the other one, which is the one it says once turned over, and one at its start is laid out at the left
        // as ever, and ends up at the right.
        let align = match (said, self.starts_at_right()) {
          (crate::components::styled_text::CellAlign::Start, _) | (_, false) => align,
          (_, true) => align.other_side(),
        };
        text.text_align = align;
        let resolve = |color: &crate::node::TextColor| color.resolve(&palette);
        let fill = if !header && row % 2 == 0 && looks.stripe.is_some() {
          looks.stripe.as_ref().and_then(resolve)
        } else {
          look.background.as_ref().and_then(resolve)
        };
        formats.push(ParagraphFormat {
          base: text,
          indent: 0.0,
          gap_before: finite(if same > 0 {
            held_gap.unwrap_or(looks.gap)
          } else {
            looks.gap
          }),
          padding: (0.0, 0.0),
          marker: ParagraphMark::None,
          marker_text: None,
          fill: None,
          edge: None,
          continues: run,
          header: None,
          header_slot: None,
          footer: None,
          hidden,
          frames,
          fill_flat: (false, false),
          rule_under: None,
          rule_over: None,
          marker_child: None,
          cell: Some(CellFormat {
            column: usize::from(column),
            columns,
            first_row: row == 0,
            last_row: row + 1 >= rows,
            align,
            padding: (finite(look.indent), finite(look.padding_top)),
            fill,
            line: looks
              .cell
              .edge
              .as_ref()
              .and_then(|(width, edge)| Some((finite(*width), resolve(edge)?)))
              .filter(|(width, _)| *width > 0.0),
            radius: finite(looks.cell.background_radius),
            min_width: finite(looks.column_min_width),
          }),
        });
        before = Some((kind, placed));
        continue;
      }
      // A block is one run from its first paragraph, in its own look.
      let block = blocks.iter().copied().find(|block| block.paragraphs.contains(&index));
      let continues = block.map_or(run, |block| index != block.paragraphs.start);
      // Body text in a box is in the box's type, and draws nothing of its own.
      let plain = boxed && block.is_none() && leaf == ParagraphKind::Body;
      let look = block.map_or_else(|| looks.of(leaf), |block| &block.style);
      // An item stands where the text of the item of the list it is in starts, and is numbered in its own list.
      let mut outer = 0.0;
      let mut number = 0;
      if leaf.is_item() {
        let depth = usize::from(leaf.depth()).min(lists.len());
        lists.truncate(depth + 1);
        outer = depth.checked_sub(1).map_or(0.0, |parent| lists[parent].0);
        let counted = match leaf {
          ParagraphKind::Ordered { start, .. } => Some(
            lists
              .get(depth)
              .and_then(|(_, last)| *last)
              .map_or(start, |last| last.saturating_add(1)),
          ),
          _ => None,
        };
        number = counted.unwrap_or(0);
        lists.truncate(depth);
        lists.push((outer + finite(look.indent), counted));
      } else {
        lists.clear();
      }
      let text = if plain {
        inner.clone()
      } else {
        let mut text = look.text(base);
        if boxed {
          // In a box, as much smaller or larger as the box makes its body text.
          text.font_size *= inner.font_size / body_size;
          text.color = inner.color;
        }
        if let Some(color) = look.color.as_ref().and_then(|color| color.resolve(&palette)) {
          text.color = color;
        }
        text
      };
      let color = |color: &crate::node::TextColor| color.resolve(&palette).unwrap_or(text.color);
      let marker = match &look.marker {
        _ if plain => ParagraphMark::None,
        ParagraphMarker::None => ParagraphMark::None,
        ParagraphMarker::Dot { size, gap, color: dot } => ParagraphMark::Dot {
          size: finite(*size),
          gap: finite(*gap),
          color: color(dot),
        },
        ParagraphMarker::Number { gap, color: digits } => ParagraphMark::Text {
          text: format!("{number}.").into(),
          gap: finite(*gap),
          color: color(digits),
        },
        ParagraphMarker::Bar { width, color: bar } => ParagraphMark::Bar {
          width: finite(*width),
          color: color(bar),
        },
        ParagraphMarker::Check {
          size,
          gap,
          radius,
          edge_width,
          edge,
          fill,
          tick,
          icon,
        } => {
          let size = finite(*size);
          let checked = matches!(leaf, ParagraphKind::Checklist { checked: true, .. }).then(|| {
            let icon = icon.as_ref().map(|icon| {
              let style = TextStyle {
                font_family: icon.family.clone(),
                font_size: size * 0.75,
                line_height: 1.0,
                color: color(tick),
                ..TextStyle::default()
              };
              (style, icon.glyph)
            });
            (color(fill), icon)
          });
          ParagraphMark::Check {
            size,
            gap: finite(*gap),
            radius: finite(*radius),
            edge: (finite(*edge_width), color(edge)),
            checked,
          }
        }
        ParagraphMarker::Rule { thickness, color: line } => ParagraphMark::Rule {
          thickness: finite(*thickness),
          color: color(line),
        },
        // A summary's chevron is a box with no edge and no fill that shows its icon: a press on it is taken as
        // one on the box of an item of a checklist is.
        ParagraphMarker::Fold {
          size,
          gap,
          color: ink,
          open,
          closed,
        } => {
          let size = finite(*size);
          let icon = match leaf {
            ParagraphKind::Summary { open: true } => open,
            _ => closed,
          };
          let style = TextStyle {
            font_family: icon.family.clone(),
            font_size: size,
            line_height: 1.0,
            color: color(ink),
            ..TextStyle::default()
          };
          ParagraphMark::Check {
            size,
            gap: finite(*gap),
            radius: 0.0,
            edge: (0.0, color(ink)),
            checked: Some((crate::node::color::Color::new(0, 0, 0, 0), Some((style, icon.glyph)))),
          }
        }
        ParagraphMarker::Label { gap, color: ink } => match leaf {
          ParagraphKind::Footnote { label } => ParagraphMark::Text {
            text: format!("[^{label}]").into(),
            gap: finite(*gap),
            color: color(ink),
          },
          _ => ParagraphMark::None,
        },
        ParagraphMarker::Mark { gap, color: ink } => match leaf {
          ParagraphKind::Footnote { label } => ParagraphMark::Text {
            text: label.into(),
            gap: finite(*gap),
            color: color(ink),
          },
          _ => ParagraphMark::None,
        },
      };
      // What a box draws is the box's: a summary and a footnote's first paragraph keep their own fill alone.
      let head = placed.starts_block();
      let fill = look
        .background
        .as_ref()
        .filter(|_| !plain)
        .and_then(|fill| fill.resolve(&palette))
        .map(|fill| (fill, finite(look.background_radius)));
      let gap_before = match (continues, look.joined, look.item_gap) {
        _ if under_summary => 0.0,
        (true, true, _) if !plain => 0.0,
        (true, false, Some(gap)) if !plain => finite(gap),
        _ if same > 0 => finite(held_gap.unwrap_or(looks.gap)),
        _ => finite(looks.gap),
      };
      // The room a block keeps over its first paragraph for the element that is its bar.
      let slot = block.and_then(|block| block.header.filter(|_| index == block.paragraphs.start));
      let slotted = slot.map(|(height, _)| ParagraphBand {
        text: "".into(),
        style: text.clone(),
        height: finite(height),
        padding_x: 0.0,
        fill: None,
        line: None,
        icon: None,
        padding_y: (0.0, 0.0),
      });
      // The band that names the run this paragraph starts: a block of code's language, `math` over a block of
      // math, or the title the band has for every run of its kind.
      let header = look
        .header
        .as_ref()
        .filter(|_| !continues && block.is_none() && !plain && !head)
        .and_then(|header| {
          let name = match leaf {
            ParagraphKind::Math => Some("math"),
            leaf => leaf.language(),
          }
          .map(std::sync::Arc::<str>::from)
          .or_else(|| header.title.clone())?;
          Some(band(header, &name, &text))
        });
      let edge = look
        .edge
        .as_ref()
        .filter(|_| !plain && !head)
        .map(|(width, edge)| (finite(*width), color(edge)))
        .filter(|(width, _)| *width > 0.0);
      // A summary's fill is square under where what its block holds is shown under it.
      let open_under = matches!(leaf, ParagraphKind::Summary { .. })
        && folded.is_none_or(|(_, start)| start != index)
        && kinds
          .get(index + 1)
          .is_some_and(|next| next.is_line() || next.placed().goes_on(Some(&placed), path.len() - 1));
      formats.push(ParagraphFormat {
        marker_child: None,
        header: slotted.or(header),
        header_slot: slot.map(|(_, child)| child),
        footer: block.and_then(|block| block.footer.filter(|_| index == block.last_shown())),
        hidden: block.is_some_and(|block| block.hides(index)) || hidden,
        cell: None,
        frames,
        fill_flat: (false, open_under),
        rule_under: look
          .rule_under
          .as_ref()
          .filter(|_| !plain)
          .and_then(|(thickness, line)| Some((finite(*thickness), line.resolve(&palette)?))),
        // The line over the footnotes a document shows at its end: over the first of them, which is numbered 1.
        rule_over: looks
          .footnotes_rule
          .as_ref()
          .filter(|_| {
            // A footnote's first paragraph stands in the footnote it starts, and in nothing else here.
            path.len() <= 1
              && path.iter().all(|block| matches!(block, Container::Footnote(_)))
              && matches!(leaf, ParagraphKind::Footnote { label } if label == "1.")
          })
          .and_then(|(thickness, line, width, room)| {
            Some((
              finite(*thickness),
              line.resolve(&palette)?,
              finite(*width),
              finite(*room),
            ))
          }),
        marker_text: look.marker_text(&text),
        base: text,
        indent: if plain || matches!(leaf, ParagraphKind::Footnote { .. }) {
          0.0
        } else {
          outer + finite(look.indent)
        },
        gap_before,
        padding: if plain {
          (0.0, 0.0)
        } else {
          (finite(look.padding_top), finite(look.padding_bottom))
        },
        marker,
        fill,
        edge,
        continues,
      });
      before = Some((kind, placed));
    }
    formats
  }
}

/// `styles`, in the order of the text, with the character of each of `objects` given a style of its own: a box
/// of the size `sizes` has for it, in the type `base` gives for its byte, which the caret goes past as one thing.
/// A style that covered the character is cut around it.
fn with_objects<'a>(
  styles: Vec<TokenStyle>,
  objects: &[InlineObject],
  sizes: &[Option<Size>],
  base: impl Fn(usize) -> &'a TextStyle,
) -> Vec<TokenStyle> {
  if objects.is_empty() {
    return styles;
  }
  let boxed = |index: usize, object: &InlineObject| {
    let text = base(object.at).clone();
    let line = (text.font_size * text.line_height).max(1.0);
    let size = sizes.get(index).copied().flatten().unwrap_or(Size::new(line, line));
    TokenStyle {
      range: object.range(),
      text,
      padding: 0.0,
      fill: None,
      lines: TextLines::default(),
      chip: TokenChip {
        atomic: true,
        object: Some((size.width, size.height)),
        block: object.kind != crate::components::InlineObjectKind::Picture,
        fills: matches!(
          object.kind,
          crate::components::InlineObjectKind::Code | crate::components::InlineObjectKind::View
        ),
        ..TokenChip::default()
      },
    }
  };
  let mut out = Vec::with_capacity(styles.len() + objects.len() * 2);
  let mut objects = objects.iter().enumerate().peekable();
  for mut style in styles {
    // Every object that starts before this style ends is before it or in it: a span never splits a character.
    while let Some((index, object)) = objects.next_if(|(_, object)| object.at < style.range.end) {
      let range = object.range();
      if range.start > style.range.start {
        out.push(TokenStyle {
          range: style.range.start..range.start,
          ..style.clone()
        });
      }
      out.push(boxed(index, object));
      style.range.start = style.range.start.max(range.end);
    }
    if style.range.start < style.range.end {
      out.push(style);
    }
  }
  out.extend(objects.map(|(index, object)| boxed(index, object)));
  out
}
