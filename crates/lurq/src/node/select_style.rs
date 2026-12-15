use crate::{
  app::theme::{BorderSize, PaletteColor, RadiusSize, Theme, TypographyStyle},
  layout::{scrollbar::ScrollBarStyle, text_style::TextStyle},
  node::{
    BackgroundColor, BoxShadowValue, Node, SpacingValue, TextColor,
    border::{Border, BorderRadius, Borders, ThemedBorderRadius},
    border_size_value::BorderSizeValue,
    outline::Outline,
    padding::Padding,
    radius_value::RadiusValue,
    select_icon::{SelectCheckmarkPosition, SelectIcon},
  },
};

/// Visual style for one box-like part of a `Select` (the trigger, the menu
/// container, or an option row). Every field is optional so state overrides
/// (hovered/focused/open/selected/highlighted/disabled) can merge on top of a
/// base part.
#[derive(Clone, Default)]
pub struct SelectPartStyle {
  pub(crate) background: Option<BackgroundColor>,
  pub(crate) border: Option<Borders>,
  pub(crate) border_radius: Option<ThemedBorderRadius>,
  pub(crate) box_shadow: Option<BoxShadowValue>,
  /// A ring around the part, as a node's outline is: the trigger's focus ring. Painted on the trigger only.
  pub(crate) outline: Option<Outline>,
  pub(crate) padding: Option<Padding>,
  pub(crate) text: Option<TextStyle>,
  pub(crate) typography: Option<TypographyStyle>,
  pub(crate) text_color: Option<TextColor>,
  pub(crate) opacity: Option<f32>,
  pub(crate) min_width: Option<f32>,
  pub(crate) min_height: Option<f32>,
}

impl SelectPartStyle {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn background(mut self, color: impl Into<BackgroundColor>) -> Self {
    self.background = Some(color.into());
    self
  }

  pub fn rounded(mut self, radius: impl Into<RadiusValue>) -> Self {
    self.border_radius = Some(ThemedBorderRadius::all(radius));
    self
  }

  pub fn corner_radius_custom(mut self, radius: BorderRadius) -> Self {
    self.border_radius = Some(radius.into());
    self
  }

  pub fn border_inside(mut self, width: impl Into<BorderSizeValue>, color: impl Into<BackgroundColor>) -> Self {
    self.border = Some(Borders::all(Border::inside(width, color)));
    self
  }

  pub fn border_outside(mut self, width: impl Into<BorderSizeValue>, color: impl Into<BackgroundColor>) -> Self {
    self.border = Some(Borders::all(Border::outside(width, color)));
    self
  }

  pub fn border_center(mut self, width: impl Into<BorderSizeValue>, color: impl Into<BackgroundColor>) -> Self {
    self.border = Some(Borders::all(Border::center(width, color)));
    self
  }

  pub fn border_custom(mut self, border: Borders) -> Self {
    self.border = Some(border);
    self
  }

  pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
    self.padding = Some(padding.into());
    self
  }

  /// An explicit text style. A [`typography`](Self::typography) role, when
  /// set, takes precedence over it.
  pub fn text(mut self, text: TextStyle) -> Self {
    self.text = Some(text);
    self
  }

  /// Text in a theme typography role.
  pub fn typography(mut self, typography: impl Into<TypographyStyle>) -> Self {
    self.typography = Some(typography.into());
    self
  }

  /// Text colour, a `Color` or a `PaletteColor` role; overrides the colour of
  /// the text style or typography role.
  pub fn text_color(mut self, color: impl Into<TextColor>) -> Self {
    self.text_color = Some(color.into());
    self
  }

  /// A box shadow: a `ShadowStyle` role, one `BoxShadow` or a list. Inset
  /// shadows draw rings inside the part without changing its border.
  pub fn box_shadow(mut self, shadow: impl Into<BoxShadowValue>) -> Self {
    self.box_shadow = Some(shadow.into());
    self
  }

  /// A ring around the part, painted over the select: the line, its color
  /// and its distance from the part's edge, as a node's outline has them. A
  /// negative offset draws it inside the edge. The trigger paints it; the
  /// menu and the option rows do not.
  pub fn outline(mut self, outline: Outline) -> Self {
    self.outline = Some(outline);
    self
  }

  /// Opacity of the part and its content, `0.0..=1.0`. Applies to the menu
  /// and option rows; the trigger ignores it.
  pub fn opacity(mut self, opacity: f32) -> Self {
    self.opacity = Some(opacity.clamp(0.0, 1.0));
    self
  }

  pub fn min_width(mut self, width: f32) -> Self {
    self.min_width = Some(width);
    self
  }

  pub fn min_height(mut self, height: f32) -> Self {
    self.min_height = Some(height);
    self
  }

  pub(crate) fn merge_from(&mut self, other: &Self) {
    if other.background.is_some() {
      self.background = other.background.clone();
    }
    if other.border.is_some() {
      self.border = other.border.clone();
    }
    if other.border_radius.is_some() {
      self.border_radius = other.border_radius;
    }
    if other.padding.is_some() {
      self.padding = other.padding;
    }
    if other.box_shadow.is_some() {
      self.box_shadow = other.box_shadow.clone();
    }
    if other.outline.is_some() {
      self.outline = other.outline.clone();
    }
    if other.text.is_some() {
      self.text = other.text.clone();
    }
    if other.typography.is_some() {
      self.typography = other.typography;
    }
    if other.text_color.is_some() {
      self.text_color = other.text_color.clone();
    }
    if other.opacity.is_some() {
      self.opacity = other.opacity;
    }
    if other.min_width.is_some() {
      self.min_width = other.min_width;
    }
    if other.min_height.is_some() {
      self.min_height = other.min_height;
    }
  }

  /// The text style glyphs without a typography role inherit.
  pub(crate) fn text_style(&self) -> Option<&TextStyle> {
    self.text.as_ref()
  }

  /// A text node for `content` in this part's text style.
  pub(crate) fn text_node(&self, content: &str) -> Node {
    let node = match (self.typography, self.text.as_ref()) {
      (Some(typography), _) => Node::text(content).text_variant(typography),
      (None, Some(style)) => Node::text_styled(content, style.clone()),
      (None, None) => Node::text(content),
    };
    self.inked(node)
  }

  /// A text node for an option's label in this part, the option's row or the trigger that shows it chosen: in the
  /// part's text style, with the option's own type over it where it has one. The color is the part's either way.
  pub(crate) fn label_node(&self, label: &str, own: Option<&OptionType>) -> Node {
    match own {
      Some(own) => self.inked(Node::text_styled(label, own.over(self))),
      None => self.text_node(label),
    }
  }

  /// `text` in this part's text color, where it has one.
  fn inked(&self, text: Node) -> Node {
    match &self.text_color {
      Some(color) => text.text_color(color.clone()),
      None => text,
    }
  }
}

/// The type an option's label is drawn in over the type of the part it is in: a typography role, a font family, or
/// both (`SelectOption::typography`, `SelectOption::font_family`), read from the theme the select is built in when
/// the label is drawn.
#[derive(Clone)]
pub(crate) struct OptionType {
  pub(crate) theme: Theme,
  pub(crate) role: Option<TypographyStyle>,
  pub(crate) family: Option<crate::ui::FontFamily>,
}

impl OptionType {
  /// The text style of a label in `part` with the option's own type over it. A role sets what a role of a part's
  /// style sets (the family, the size, the weight, the slant, the line's height and the spacing of the letters);
  /// the family is over the role's. The rest is the part's: its color, its alignment.
  pub(crate) fn over(&self, part: &SelectPartStyle) -> TextStyle {
    let mut style = match (part.typography, part.text.as_ref()) {
      (Some(role), _) => self.theme.typography_style(role),
      (None, Some(style)) => style.clone(),
      (None, None) => self.theme.default_text_style(),
    };
    if let Some(role) = self.role {
      let role = self.theme.typography_style(role);
      style.font_family = role.font_family;
      style.font_size = role.font_size;
      style.weight = role.weight;
      style.style = role.style;
      style.line_height = role.line_height;
      style.letter_spacing = role.letter_spacing;
    }
    match &self.family {
      Some(crate::ui::FontFamily::Sans) => style.font_family = self.theme.sans_family(),
      Some(crate::ui::FontFamily::Mono) => style.font_family = self.theme.mono_family(),
      Some(crate::ui::FontFamily::Named(name)) => style.font_family = name.clone(),
      None => {}
    }
    style
  }
}

/// Full styling surface for a `Select`. Base parts are always present; the
/// state-specific parts (`*_hovered`, `*_focused`, `trigger_open`,
/// `option_selected`, `option_highlighted`, `option_disabled`, ...) merge onto
/// their base when active.
///
/// Option rows merge, in order: `option`, then `option_selected` when
/// selected, `option_hovered` under the pointer, the keyboard highlight, the
/// selected-and-hovered and selected-and-highlighted parts, and finally
/// `option_disabled`. The keyboard highlight uses `option_highlighted` and
/// `option_selected_highlighted` when `option_highlighted` is set; otherwise
/// it looks like the pointer hover (`option_hovered` /
/// `option_selected_hovered`).
///
/// It is a box of its parts: seventeen part styles are some 14 KB, and a style handed through its builders, each
/// taking it and giving it back, was copied whole at each step, which a build without optimizations kept on the
/// stack for every step (a combobox's 200 KB of stack, a select's 460 KB).
#[derive(Clone)]
pub struct SelectStyle(Box<SelectStyleParts>);

impl std::ops::Deref for SelectStyle {
  type Target = SelectStyleParts;

  fn deref(&self) -> &SelectStyleParts {
    &self.0
  }
}

impl std::ops::DerefMut for SelectStyle {
  fn deref_mut(&mut self) -> &mut SelectStyleParts {
    &mut self.0
  }
}

/// What a [`SelectStyle`] holds.
#[derive(Clone)]
pub struct SelectStyleParts {
  /// What the trigger's fill and edge change with, under the pointer, focused and open: none, at once, unless told.
  pub(crate) trigger_transitions: Vec<crate::animation::Transition>,
  /// What an option's fill changes with, under the pointer and the keys.
  pub(crate) option_transitions: Vec<crate::animation::Transition>,
  pub(crate) trigger: SelectPartStyle,
  pub(crate) trigger_hovered: Option<SelectPartStyle>,
  pub(crate) trigger_focused: Option<SelectPartStyle>,
  pub(crate) trigger_open: Option<SelectPartStyle>,
  pub(crate) placeholder_text: Option<TextStyle>,
  pub(crate) trigger_gap: SpacingValue,
  pub(crate) menu: SelectPartStyle,
  pub(crate) menu_scrollbar: Option<ScrollBarStyle>,
  pub(crate) option: SelectPartStyle,
  pub(crate) option_hovered: Option<SelectPartStyle>,
  pub(crate) option_selected: Option<SelectPartStyle>,
  pub(crate) option_selected_hovered: Option<SelectPartStyle>,
  pub(crate) option_highlighted: Option<SelectPartStyle>,
  pub(crate) option_selected_highlighted: Option<SelectPartStyle>,
  pub(crate) option_disabled: Option<SelectPartStyle>,
  /// Merged over an option drawn faded while it can be chosen (`SelectOption::faded`); the disabled look where
  /// none is given.
  pub(crate) option_faded: Option<SelectPartStyle>,
  pub(crate) option_detail: SelectPartStyle,
  pub(crate) option_hint: SelectPartStyle,
  pub(crate) group_label: SelectPartStyle,
  pub(crate) separator: SelectPartStyle,
  pub(crate) option_adornment_gap: SpacingValue,
  /// How the options stand in the list and what an option holds besides its label: see [`OptionLayout`].
  pub(crate) layout: OptionLayout,
  pub(crate) chevron: SelectIcon,
  pub(crate) chevron_open: Option<SelectIcon>,
  pub(crate) chevron_color: Option<TextColor>,
  pub(crate) chevron_size: f32,
  pub(crate) checkmark: SelectIcon,
  pub(crate) checkmark_unchecked: Option<SelectIcon>,
  pub(crate) checkmark_color: Option<TextColor>,
  pub(crate) checkmark_size: Option<f32>,
  pub(crate) checkmark_position: SelectCheckmarkPosition,
  pub(crate) checkmark_gap: SpacingValue,
  pub(crate) single_checkmark: bool,
  pub(crate) min_menu_width: f32,
  pub(crate) menu_fits_options: bool,
  pub(crate) max_menu_height: f32,
  pub(crate) menu_gap: f32,
  /// What the list plays as it opens and as it closes where it opened under its trigger, and where it opened over
  /// it: the panel's `enter` and `exit` with the side state on (`ui::SelectPart::Panel`).
  pub(crate) menu_motion: [SelectMenuMotion; 2],
  /// The theme the parts were resolved in, where a recipe gave them: what an option's own type is read from. With
  /// none, it is the theme of what is being rendered where the select is built.
  pub(crate) theme: Option<Theme>,
}

/// How the options of a select stand in its list, and what an option holds besides its label: the room between two
/// options and under a group's label, the room between an option's label and its detail, where the elements beside
/// a label of two lines stand, and the looks of an option's suffix and of its icon.
#[derive(Clone)]
pub(crate) struct OptionLayout {
  /// The room between two options of the open list.
  pub(crate) gap: f32,
  /// The room between a group's label and its first option, where it is not `gap`.
  pub(crate) group_gap: Option<f32>,
  /// The room between an option's label and its detail line.
  pub(crate) detail_gap: f32,
  /// Whether the elements before and after the label of an option with a detail line stand in the middle of the
  /// row, and not on the label's line.
  pub(crate) elements_centered: bool,
  /// The text of an option's suffix (`SelectOption::suffix`), over the row's or the trigger's.
  pub(crate) suffix: SelectPartStyle,
  /// The room between an option's label and its suffix.
  pub(crate) suffix_gap: f32,
  /// The icon of an option (`SelectOption::icon`) in the list.
  pub(crate) icon: OptionIconStyle,
  /// The icon of the chosen option in the closed field, over `icon`.
  pub(crate) value_icon: OptionIconStyle,
}

impl Default for OptionLayout {
  fn default() -> Self {
    Self {
      gap: 0.0,
      group_gap: None,
      detail_gap: 0.0,
      elements_centered: false,
      suffix: SelectPartStyle::default(),
      suffix_gap: 4.0,
      icon: OptionIconStyle::default(),
      value_icon: OptionIconStyle::default(),
    }
  }
}

/// The look of an option's icon: its side, the icon's own (16) with none, and its color, the color of the text it
/// stands beside with none. A side of 0 is no icon.
#[derive(Clone, Default)]
pub(crate) struct OptionIconStyle {
  pub(crate) size: Option<f32>,
  pub(crate) color: Option<TextColor>,
}

impl OptionIconStyle {
  /// This look with what `over` says laid over it.
  pub(crate) fn merged(&self, over: &Self) -> Self {
    Self {
      size: over.size.or(self.size),
      color: over.color.clone().or_else(|| self.color.clone()),
    }
  }

  /// The glyph `name` of `theme` in this look, in `ink` where it has no color of its own: `None` where its side is
  /// 0.
  pub(crate) fn build(&self, name: &crate::ui::Name, ink: Option<&TextColor>, theme: &Theme) -> Option<Node> {
    if self.size.is_some_and(|size| size <= 0.0) {
      return None;
    }
    let mut icon = crate::ui::Icon::new(name.clone());
    if let Some(size) = self.size {
      icon = icon.size(size);
    }
    if let Some(color) = self.color.as_ref().or(ink) {
      icon = icon.color(color.clone());
    }
    Some(icon.build(theme).into_node())
  }
}

/// What a select's list plays as it opens and as it closes, on one side of its trigger.
#[derive(Clone, Default)]
pub(crate) struct SelectMenuMotion {
  pub(crate) enter: Option<crate::animation::Animation>,
  pub(crate) exit: Option<crate::animation::Animation>,
}

/// Width of the checkmark slot when no `checkmark_size` is set.
pub(crate) const DEFAULT_CHECKMARK_SLOT: f32 = 16.0;

/// Interaction state of one option row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SelectOptionState {
  pub(crate) hovered: bool,
  pub(crate) highlighted: bool,
  pub(crate) selected: bool,
  pub(crate) disabled: bool,
  /// Drawn faded, and chosen as any other (`SelectOption::faded`).
  pub(crate) faded: bool,
}

/// The roles of 0.62's select, which the legacy theme gives and a theme with no recipe for the engine's select
/// keeps: the roles that replaced those of lurq 0.61.
mod legacy {
  use crate::app::theme::PaletteColor;

  pub(super) const TRIGGER: PaletteColor = PaletteColor::Background;
  pub(super) const EDGE: PaletteColor = PaletteColor::Border;
  pub(super) const FOCUS: PaletteColor = PaletteColor::Ring;
  pub(super) const MENU: PaletteColor = PaletteColor::Card;
  pub(super) const HOVERED: PaletteColor = PaletteColor::Canvas;
  pub(super) const SELECTED: PaletteColor = PaletteColor::Primary;
  pub(super) const SELECTED_HOVERED: PaletteColor = PaletteColor::PrimaryHover;
  pub(super) const MUTED: PaletteColor = PaletteColor::MutedForeground;
}

/// The recipe of the colors of the engine's select, by the parts and states of [`ui::Select`](crate::ui::Select)
/// ([`SelectPart`](crate::ui::SelectPart), [`SelectState`](crate::ui::SelectState)): the trigger's fill and edge,
/// under the pointer, focused and open; the panel's fill and edge; an item's fill under the pointer, chosen, and
/// chosen under the pointer; the ink of a detail, a hint and a group's label; the separator's fill.
fn colors(
  trigger: impl Into<BackgroundColor>,
  edge: impl Into<BackgroundColor>,
  focus: impl Into<BackgroundColor>,
  menu: impl Into<BackgroundColor>,
  hovered: impl Into<BackgroundColor>,
  selected: impl Into<BackgroundColor>,
  selected_hovered: impl Into<BackgroundColor>,
  muted: impl Into<TextColor>,
) -> crate::ui::Recipe {
  use crate::ui::{Recipe, SelectPart::*, SelectState, Selector};
  let line = |color: BackgroundColor| Border::inside(BorderSize::Sm, color);
  let (edge, focus, muted) = (edge.into(), focus.into(), muted.into());
  Recipe::new()
    .base(Trigger, |s| s.background(trigger).border(line(edge.clone())))
    .hovered(Trigger, |s| s.border(line(focus.clone())))
    .focus_visible(Trigger, |s| s.border(line(focus.clone())))
    .state(SelectState::Open, Trigger, |s| s.border(line(focus)))
    .base(Panel, |s| s.background(menu).border(line(edge.clone())))
    .hovered(Item, |s| s.background(hovered))
    .state(SelectState::Selected, Item, |s| s.background(selected))
    .when(Selector::new().state(SelectState::Selected).hovered(), Item, |s| {
      s.background(selected_hovered)
    })
    .base(Detail, |s| s.foreground(muted.clone()))
    .base(Hint, |s| s.foreground(muted.clone()))
    .base(Group, |s| s.foreground(muted))
    .base(Separator, |s| s.background(edge))
}

/// The engine's select ([`components::Select`](crate::components::Select)) takes the colors of its style from the
/// theme, through this recipe: an app restyles every select it builds with the engine's
/// (`theme.ui.patch::<SelectStyle>(..)`) as it restyles a component of the design system. The sizes, paddings and
/// type stay the style's own.
impl crate::ui::Themed for SelectStyle {
  const NAME: &'static str = "engine_select";
  type Renderer = ();

  /// The design's roles for 0.62's look of the select: the background's fill in an edge of the border, the ring's
  /// color under the pointer, focused and open; a panel on the card's color; an item on the canvas under the
  /// pointer and on the primary color while it is chosen; what is muted in the muted foreground.
  fn recipe() -> crate::ui::Recipe {
    use PaletteColor::*;
    colors(
      Background,
      Border,
      Ring,
      Card,
      Canvas,
      Primary,
      PrimaryHover,
      MutedForeground,
    )
  }
}

impl Default for SelectStyle {
  /// The style in the colors the theme of what is being built gives the engine's select.
  fn default() -> Self {
    use crate::ui::{
      Interaction::{FocusVisible, Hovered},
      Name,
      SelectPart::*,
      SelectState,
      engine_look::EngineLook,
    };
    let look = EngineLook::of::<Self>(&[]);
    let open = EngineLook::of::<Self>(&[Name::from(SelectState::Open)]);
    let selected = EngineLook::of::<Self>(&[Name::from(SelectState::Selected)]);
    let fill = |look: &EngineLook, part, interaction, or: PaletteColor| {
      look.fill(part, interaction).unwrap_or(BackgroundColor::Palette(or))
    };
    let edge = |look: &EngineLook, part, interaction| {
      look
        .edge(part, interaction)
        .unwrap_or(BackgroundColor::Palette(legacy::EDGE))
    };
    let focus = |look: &EngineLook, interaction| {
      look
        .edge(Trigger, interaction)
        .unwrap_or(BackgroundColor::Palette(legacy::FOCUS))
    };
    let muted = |part| look.ink(part).unwrap_or(TextColor::Palette(legacy::MUTED));
    Self(Box::new(SelectStyleParts {
      trigger_transitions: Vec::new(),
      option_transitions: Vec::new(),
      trigger: SelectPartStyle::new()
        .background(fill(&look, Trigger, None, legacy::TRIGGER))
        .border_inside(BorderSize::Sm, edge(&look, Trigger, None))
        .rounded(RadiusSize::Md)
        .padding(Padding::symmetric(10.0, 8.0))
        .min_height(36.0),
      trigger_hovered: Some(SelectPartStyle::new().border_inside(BorderSize::Sm, focus(&look, Some(Hovered)))),
      trigger_focused: Some(SelectPartStyle::new().border_inside(BorderSize::Sm, focus(&look, Some(FocusVisible)))),
      trigger_open: Some(SelectPartStyle::new().border_inside(BorderSize::Sm, focus(&open, None))),
      menu: SelectPartStyle::new()
        .background(fill(&look, Panel, None, legacy::MENU))
        .border_inside(BorderSize::Sm, edge(&look, Panel, None))
        .rounded(RadiusSize::Md),
      option: SelectPartStyle::new().padding(Padding::symmetric(10.0, 0.0)),
      option_hovered: Some(SelectPartStyle::new().background(fill(&look, Item, Some(Hovered), legacy::HOVERED))),
      option_selected: Some(SelectPartStyle::new().background(fill(&selected, Item, None, legacy::SELECTED))),
      option_selected_hovered: Some(SelectPartStyle::new().background(fill(
        &selected,
        Item,
        Some(Hovered),
        legacy::SELECTED_HOVERED,
      ))),
      option_disabled: Some(SelectPartStyle::new().opacity(0.45)),
      option_faded: None,
      option_detail: SelectPartStyle::new()
        .typography(TypographyStyle::Caption)
        .text_color(muted(Detail)),
      option_hint: SelectPartStyle::new()
        .typography(TypographyStyle::Caption)
        .text_color(muted(Hint)),
      group_label: SelectPartStyle::new()
        .typography(TypographyStyle::Caption)
        .text_color(muted(Group))
        .padding(Padding::symmetric(10.0, 6.0)),
      separator: SelectPartStyle::new()
        .background(fill(&look, Separator, None, legacy::EDGE))
        .padding(Padding::symmetric(0.0, 4.0)),
      ..*Self::unstyled().0
    }))
  }
}

impl SelectStyle {
  /// 0.62's roles: the recipe [`UiDefinition::legacy`](crate::ui::UiDefinition::legacy) gives the engine's select.
  pub(crate) fn legacy_recipe() -> crate::ui::Recipe {
    use legacy::*;
    colors(TRIGGER, EDGE, FOCUS, MENU, HOVERED, SELECTED, SELECTED_HOVERED, MUTED)
  }
}

impl SelectStyle {
  pub fn new() -> Self {
    Self::default()
  }

  /// A style without fills, borders, padding or state parts, for an app that
  /// styles the select itself. Its trigger paints nothing until a part sets
  /// a `background` or border.
  pub fn unstyled() -> Self {
    Self(Box::new(SelectStyleParts {
      trigger_transitions: Vec::new(),
      option_transitions: Vec::new(),
      trigger: SelectPartStyle::default(),
      trigger_hovered: None,
      trigger_focused: None,
      trigger_open: None,
      placeholder_text: None,
      trigger_gap: SpacingValue::from(8.0),
      menu: SelectPartStyle::default(),
      menu_scrollbar: None,
      option: SelectPartStyle::default(),
      option_hovered: None,
      option_selected: None,
      option_selected_hovered: None,
      option_highlighted: None,
      option_selected_highlighted: None,
      option_disabled: None,
      option_faded: None,
      option_detail: SelectPartStyle::default(),
      option_hint: SelectPartStyle::default(),
      group_label: SelectPartStyle::default(),
      separator: SelectPartStyle::default(),
      option_adornment_gap: SpacingValue::from(8.0),
      layout: OptionLayout::default(),
      chevron: SelectIcon::default_chevron(),
      chevron_open: None,
      chevron_color: None,
      chevron_size: 10.0,
      checkmark: SelectIcon::default_checkmark(),
      checkmark_unchecked: None,
      checkmark_color: None,
      checkmark_size: None,
      checkmark_position: SelectCheckmarkPosition::Leading,
      checkmark_gap: SpacingValue::from(6.0),
      single_checkmark: false,
      min_menu_width: 0.0,
      menu_fits_options: false,
      max_menu_height: 240.0,
      menu_gap: 4.0,
      menu_motion: Default::default(),
      theme: None,
    }))
  }

  /// Replaces the trigger part. The default part fills the trigger with the
  /// theme's `SurfaceInput`; a part without a `background` paints no fill,
  /// so the trigger shows what is behind it, like a button or text input
  /// without a background.
  pub fn trigger(mut self, style: SelectPartStyle) -> Self {
    self.trigger = style;
    self
  }

  pub fn trigger_hovered(mut self, style: SelectPartStyle) -> Self {
    self.trigger_hovered = Some(style);
    self
  }

  /// Merged over the trigger while the select has keyboard focus
  /// (focus-visible, like a browser's select ring: a click does not show it),
  /// after the hovered part.
  pub fn trigger_focused(mut self, style: SelectPartStyle) -> Self {
    self.trigger_focused = Some(style);
    self
  }

  /// Merged over the trigger while the menu is open, after the hovered and
  /// focused parts.
  pub fn trigger_open(mut self, style: SelectPartStyle) -> Self {
    self.trigger_open = Some(style);
    self
  }

  pub fn placeholder_text(mut self, style: TextStyle) -> Self {
    self.placeholder_text = Some(style);
    self
  }

  /// Space between the default trigger's label and its chevron; a number or
  /// a spacing role. Defaults to 8.
  pub fn trigger_gap(mut self, gap: impl Into<SpacingValue>) -> Self {
    self.trigger_gap = gap.into();
    self
  }

  /// The menu container. Its padding insets the options inside the scroll
  /// viewport; its box shadow paints around the menu.
  pub fn menu(mut self, style: SelectPartStyle) -> Self {
    self.menu = style;
    self
  }

  /// The menu's scrollbar; the theme scrollbar when unset.
  pub fn menu_scrollbar(mut self, style: ScrollBarStyle) -> Self {
    self.menu_scrollbar = Some(style);
    self
  }

  pub fn option(mut self, style: SelectPartStyle) -> Self {
    self.option = style;
    self
  }

  /// Merged over an option under the pointer. The pointer hover changes the
  /// row's fill, border and box shadow; text styling follows the row's other
  /// states.
  pub fn option_hovered(mut self, style: SelectPartStyle) -> Self {
    self.option_hovered = Some(style);
    self
  }

  pub fn option_selected(mut self, style: SelectPartStyle) -> Self {
    self.option_selected = Some(style);
    self
  }

  pub fn option_selected_hovered(mut self, style: SelectPartStyle) -> Self {
    self.option_selected_hovered = Some(style);
    self
  }

  /// Merged over the option the keyboard highlight is on. Setting it
  /// separates the highlight from the pointer hover, e.g. an inset ring drawn
  /// with an inset `box_shadow` that composes with the hover fill.
  pub fn option_highlighted(mut self, style: SelectPartStyle) -> Self {
    self.option_highlighted = Some(style);
    self
  }

  /// Merged over a selected option the keyboard highlight is on, after
  /// `option_highlighted`. Only used when `option_highlighted` is set.
  pub fn option_selected_highlighted(mut self, style: SelectPartStyle) -> Self {
    self.option_selected_highlighted = Some(style);
    self
  }

  /// Merged last over a disabled option. Disabled options never take the
  /// pointer hover or the keyboard highlight.
  pub fn option_disabled(mut self, style: SelectPartStyle) -> Self {
    self.option_disabled = Some(style);
    self
  }

  /// Merged over an option drawn faded while it can still be chosen (`SelectOption::faded`), after its hover, its
  /// highlight and its selection: it takes the pointer and the keys as any other. Where none is given it looks as
  /// a disabled option does ([`option_disabled`](Self::option_disabled)).
  pub fn option_faded(mut self, style: SelectPartStyle) -> Self {
    self.option_faded = Some(style);
    self
  }

  /// Text style of an option's detail line (see `SelectOption::detail`); only
  /// its text fields apply.
  pub fn option_detail(mut self, style: SelectPartStyle) -> Self {
    self.option_detail = style;
    self
  }

  /// Text style of an option's hint (see `SelectOption::hint`); only its
  /// text fields apply.
  pub fn option_hint(mut self, style: SelectPartStyle) -> Self {
    self.option_hint = style;
    self
  }

  /// The row of a group's label (see `SelectOption::group`): its padding,
  /// fill, text style and colour.
  pub fn group_label(mut self, style: SelectPartStyle) -> Self {
    self.group_label = style;
    self
  }

  /// The line between groups (see `SelectOption::group`): its `background`
  /// is the line's colour, its `min_height` the line's thickness (1 when
  /// unset) and its `padding` the room around the line.
  pub fn separator(mut self, style: SelectPartStyle) -> Self {
    self.separator = style;
    self
  }

  /// The room between two options of the open list, in logical pixels; none unless told. A group's separator
  /// keeps its own padding.
  pub fn option_gap(mut self, gap: f32) -> Self {
    self.layout.gap = gap.max(0.0);
    self
  }

  /// The room between a group's label and its first option, where it is not the
  /// [`option_gap`](Self::option_gap).
  pub fn group_gap(mut self, gap: f32) -> Self {
    self.layout.group_gap = Some(gap.max(0.0));
    self
  }

  /// The room between an option's label and its detail line (see `SelectOption::detail`); none unless told.
  pub fn option_detail_gap(mut self, gap: f32) -> Self {
    self.layout.detail_gap = gap.max(0.0);
    self
  }

  /// Whether the elements before and after the label of an option with a detail line stand in the middle of the
  /// row. Off unless told: they stand on the label's line.
  pub fn option_elements_centered(mut self, centered: bool) -> Self {
    self.layout.elements_centered = centered;
    self
  }

  /// Text style of an option's suffix (see `SelectOption::suffix`), in the menu and on the closed field; only
  /// its text fields apply.
  pub fn option_suffix(mut self, style: SelectPartStyle) -> Self {
    self.layout.suffix = style;
    self
  }

  /// The room between an option's label and its suffix. Defaults to 4.
  pub fn option_suffix_gap(mut self, gap: f32) -> Self {
    self.layout.suffix_gap = gap.max(0.0);
    self
  }

  /// The side and the color of an option's icon (see `SelectOption::icon`) in the menu: the icon's own side (16)
  /// and the row's text color where `None`.
  pub fn option_icon(mut self, size: Option<f32>, color: Option<TextColor>) -> Self {
    self.layout.icon = OptionIconStyle { size, color };
    self
  }

  /// The side and the color of the chosen option's icon on the closed field, over those of
  /// [`option_icon`](Self::option_icon); a side of 0 shows none there.
  pub fn value_icon(mut self, size: Option<f32>, color: Option<TextColor>) -> Self {
    self.layout.value_icon = OptionIconStyle { size, color };
    self
  }

  /// Space between an option's label and its leading or trailing element
  /// (see `SelectOption::leading`), in the menu and on the closed field; a
  /// number or a spacing role. Defaults to 8.
  pub fn option_adornment_gap(mut self, gap: impl Into<SpacingValue>) -> Self {
    self.option_adornment_gap = gap.into();
    self
  }

  /// Replaces the chevron glyph `▾`.
  pub fn chevron(mut self, icon: SelectIcon) -> Self {
    self.chevron = icon;
    self
  }

  /// A different chevron while the menu is open; the closed chevron is used
  /// when unset.
  pub fn chevron_open(mut self, icon: SelectIcon) -> Self {
    self.chevron_open = Some(icon);
    self
  }

  /// Chevron colour, a `Color` or `PaletteColor` role.
  pub fn chevron_color(mut self, color: impl Into<TextColor>) -> Self {
    self.chevron_color = Some(color.into());
    self
  }

  /// Font size of a chevron glyph without a typography role, which sits in a
  /// slot `size + 4` wide. Typography glyphs and elements keep their natural
  /// size.
  pub fn chevron_size(mut self, size: f32) -> Self {
    self.chevron_size = size;
    self
  }

  /// Replaces the checkmark glyph `✓`.
  pub fn checkmark(mut self, icon: SelectIcon) -> Self {
    self.checkmark = icon;
    self
  }

  /// What the slot of the checkmark holds on an option that is not selected, where the rows draw the slot: the empty
  /// box of a list of checkboxes, whose `checkmark` is the checked box. Unset, it is empty.
  pub fn checkmark_unchecked(mut self, icon: SelectIcon) -> Self {
    self.checkmark_unchecked = Some(icon);
    self
  }

  /// Checkmark colour, a `Color` or `PaletteColor` role.
  pub fn checkmark_color(mut self, color: impl Into<TextColor>) -> Self {
    self.checkmark_color = Some(color.into());
    self
  }

  /// Width of the checkmark slot, which every option reserves so labels do
  /// not shift, and the font size of a checkmark glyph without a typography
  /// role. Unset, the slot is 16 wide and the glyph uses the option's text
  /// size.
  pub fn checkmark_size(mut self, size: f32) -> Self {
    self.checkmark_size = Some(size.max(0.0));
    self
  }

  pub fn checkmark_position(mut self, position: SelectCheckmarkPosition) -> Self {
    self.checkmark_position = position;
    self
  }

  /// Space between the checkmark slot and the label; a number or a spacing
  /// role. Defaults to 6.
  pub fn checkmark_gap(mut self, gap: impl Into<SpacingValue>) -> Self {
    self.checkmark_gap = gap.into();
    self
  }

  /// Shows the checkmark on the selected option of a single-select too. Off
  /// by default: single-select marks its selection with `option_selected`
  /// only. Multi-select always shows checkmarks.
  pub fn single_checkmark(mut self, show: bool) -> Self {
    self.single_checkmark = show;
    self
  }

  pub fn max_menu_height(mut self, height: f32) -> Self {
    self.max_menu_height = height;
    self
  }

  /// Keeps the open menu at least this wide when its trigger is narrower.
  /// The menu still fits inside the viewport.
  pub fn min_menu_width(mut self, width: f32) -> Self {
    self.min_menu_width = width;
    self
  }

  /// Makes the open menu as wide as its longest option, with the room a chosen option's mark takes, in place of
  /// as wide as its trigger: for a trigger that is as wide as the one value it shows. It is still no narrower
  /// than [`min_menu_width`](Self::min_menu_width) and fits inside the viewport.
  pub fn menu_fits_options(mut self, fits: bool) -> Self {
    self.menu_fits_options = fits;
    self
  }

  pub fn menu_gap(mut self, gap: f32) -> Self {
    self.menu_gap = gap;
    self
  }

  /// The trigger part resolved for the current interaction/open state.
  pub(crate) fn resolved_trigger(&self, hovered: bool, focus_visible: bool, open: bool) -> SelectPartStyle {
    let mut style = self.trigger.clone();
    if hovered && let Some(part) = &self.trigger_hovered {
      style.merge_from(part);
    }
    if focus_visible && let Some(part) = &self.trigger_focused {
      style.merge_from(part);
    }
    if open && let Some(part) = &self.trigger_open {
      style.merge_from(part);
    }
    style
  }

  /// An option row resolved for its state; see the order on [`SelectStyle`].
  pub(crate) fn resolved_option(&self, state: SelectOptionState) -> SelectPartStyle {
    let SelectOptionState {
      hovered,
      highlighted,
      selected,
      disabled,
      faded,
    } = state;
    let (hovered, highlighted) = (hovered && !disabled, highlighted && !disabled);
    let (highlight, selected_highlight) = match &self.option_highlighted {
      Some(part) => (Some(part), self.option_selected_highlighted.as_ref()),
      None => (self.option_hovered.as_ref(), self.option_selected_hovered.as_ref()),
    };
    let layers = [
      (selected, self.option_selected.as_ref()),
      (hovered, self.option_hovered.as_ref()),
      (highlighted, highlight),
      (selected && hovered, self.option_selected_hovered.as_ref()),
      (selected && highlighted, selected_highlight),
      (
        faded && !disabled,
        self.option_faded.as_ref().or(self.option_disabled.as_ref()),
      ),
      (disabled, self.option_disabled.as_ref()),
    ];
    let mut style = self.option.clone();
    for part in layers.into_iter().filter_map(|(active, part)| part.filter(|_| active)) {
      style.merge_from(part);
    }
    style
  }

  /// Whether option rows draw a checkmark slot.
  pub(crate) fn shows_checkmark(&self, multiple: bool) -> bool {
    multiple || self.single_checkmark
  }

  pub(crate) fn checkmark_slot_width(&self) -> f32 {
    self.checkmark_size.unwrap_or(DEFAULT_CHECKMARK_SLOT)
  }
}
