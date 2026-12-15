use std::sync::Arc;

use crate::{
  app::{
    ctx::OutsidePress,
    events::{KeyboardEvent, TextInputEvent},
    theme::{Theme, TypographyStyle},
  },
  components::TextInput,
  core::{ElementRef, Signal, SignalValue},
  layout::{Alignment, StackAlignment, layout_kind::Justify},
  node::{
    Element, Node, NodeUpdate, SelectAdornmentState, SelectIcon, SelectStyle, SyntheticNodeRole,
    dimension::Dimension,
    node_kind::{NodeKind, SelectChangeCallback, SelectState, TextInputState, TextOverflow},
    select_icon::SelectAdornment,
    select_state::{OptionMore, Search},
    select_style::OptionType,
  },
  ui::{FontFamily, Name},
};

enum Binding<T>
where
  T: SignalValue,
  Vec<T>: SignalValue,
{
  Single(Signal<T>),
  Multiple(Signal<Vec<T>>),
}

/// One option of a [`Select`]: a value, its label, an optional detail line
/// drawn under the label (for example why the option is disabled), optional
/// elements before and after the label (a brand mark, a status dot, a badge),
/// and whether it is disabled. Disabled options cannot be chosen by pointer
/// or keyboard, never take the hover or keyboard highlight, and are skipped
/// by arrow keys, Home/End and type-ahead.
///
/// `(value, label)` tuples convert into enabled options without a detail.
#[derive(Clone)]
pub struct SelectOption<T> {
  value: T,
  label: Arc<str>,
  detail: Option<Arc<str>>,
  leading: Option<SelectAdornment>,
  trailing: Option<SelectAdornment>,
  hint: Option<Arc<str>>,
  group: Option<Arc<str>>,
  typography: Option<TypographyStyle>,
  family: Option<FontFamily>,
  tooltip: Option<Arc<str>>,
  tooltip_when_cut: bool,
  suffix: Option<Arc<str>>,
  icon: Option<Name>,
  detail_family: Option<FontFamily>,
  disabled: bool,
  hidden: bool,
  faded: bool,
  label_overflow: TextOverflow,
  detail_overflow: TextOverflow,
}

#[lurq_macros::dynamic_builder(T = crate::dynamic::DynKey)]
impl<T> SelectOption<T> {
  pub fn new(value: T, label: impl Into<Arc<str>>) -> Self {
    Self {
      value,
      label: label.into(),
      detail: None,
      leading: None,
      trailing: None,
      hint: None,
      group: None,
      typography: None,
      family: None,
      tooltip: None,
      tooltip_when_cut: false,
      suffix: None,
      icon: None,
      detail_family: None,
      disabled: false,
      hidden: false,
      faded: false,
      label_overflow: TextOverflow::Elipsis,
      detail_overflow: TextOverflow::Elipsis,
    }
  }

  /// A second, smaller line under the label, styled by
  /// `SelectStyle::option_detail`.
  pub fn detail(mut self, detail: impl Into<Arc<str>>) -> Self {
    self.detail = Some(detail.into());
    self
  }

  /// The font family the option's [`detail`](Self::detail) line is drawn in, in place of the family every detail
  /// line of the select has: one of the theme's two, or one by name, as [`font_family`](Self::font_family) is for
  /// the label. A sentence under words, among paths in the mono family under names. The size, the weight and the
  /// color stay the select's.
  ///
  /// ```
  /// use lurq::{components::SelectOption, ui::FontFamily};
  ///
  /// let options = [
  ///   SelectOption::new("", "Choose a file…")
  ///     .detail("Opens the system's dialog")
  ///     .detail_font_family(FontFamily::Sans),
  ///   SelectOption::new("main.rs", "main.rs").detail("crates/app/src/main.rs"),
  /// ];
  /// ```
  pub fn detail_font_family(mut self, family: impl Into<FontFamily>) -> Self {
    self.detail_family = Some(family.into());
    self
  }

  /// A short second part that follows the label directly and stays whole while the label is cut: *· 5 steps*
  /// after a name a person chose. It stands `SelectStyle::option_suffix_gap` (4) after the label, in the open list
  /// and on the closed field while the option is the selected one, in the style of
  /// `SelectStyle::option_suffix` over the label's. Where the row is short the label gives way first, with an
  /// ellipsis, and a tooltip that says the label while it is cut says the label alone. The option's name for
  /// type-ahead and automation stays its label. An empty text is no suffix.
  ///
  /// ```
  /// use lurq::components::SelectOption;
  ///
  /// let option = SelectOption::new(7, "Change the release branch").suffix("· 5 steps");
  /// ```
  pub fn suffix(mut self, suffix: impl Into<Arc<str>>) -> Self {
    let suffix = suffix.into();
    self.suffix = (!suffix.is_empty()).then_some(suffix);
    self
  }

  /// A glyph of the theme's set before the label, by its name, which the select draws: in the side and the color
  /// of `SelectStyle::option_icon` in the open list, and of `SelectStyle::value_icon` on the closed field while the
  /// option is the selected one, so a theme says once how every option's icon looks, and whether the field shows
  /// one. With no side it is the icon's own (16), with no color the color of the label beside it. An element given
  /// with [`leading`](Self::leading) stands in its place.
  ///
  /// ```
  /// use lurq::{components::SelectOption, ui::icons};
  ///
  /// let option = SelectOption::new("main", "main").icon(icons::BRANCH);
  /// ```
  pub fn icon(mut self, name: impl Into<Name>) -> Self {
    self.icon = Some(name.into());
    self
  }

  /// An element drawn before the label, such as an icon or a brand mark. It
  /// keeps its own size, sits `SelectStyle::option_adornment_gap` from the
  /// label and is centred on the label's line. The closed field of a
  /// single-select shows it for the selected option.
  ///
  /// The element is decorative: the option's name for type-ahead and
  /// automation stays its label. Built menus are plain nodes, so pass an
  /// icon, SVG, text or layout element, not a stateful component.
  ///
  /// The same element is drawn in every state of the row; use
  /// [`leading_with`](Self::leading_with) for one that follows the state.
  pub fn leading(mut self, element: impl Into<Element>) -> Self {
    self.leading = Some(fixed_adornment(element.into()));
    self
  }

  /// A leading element built for the state it is drawn in: whether the
  /// option is selected, highlighted or disabled, whether it is on the closed
  /// field, and the text colour of the row or field. Called each time the
  /// row or field is built, so a mark can take the label's colour:
  ///
  /// ```ignore
  /// SelectOption::new(value, "Claude Code").leading_with(|state| mark(state.text_color.clone()))
  /// ```
  pub fn leading_with<E>(mut self, build: impl Fn(&SelectAdornmentState) -> E + Send + Sync + 'static) -> Self
  where
    E: Into<Element>,
  {
    self.leading = Some(Arc::new(move |state| build(state).into()));
    self
  }

  /// An element drawn after the label, at the row's trailing edge; otherwise
  /// like [`leading`](Self::leading).
  pub fn trailing(mut self, element: impl Into<Element>) -> Self {
    self.trailing = Some(fixed_adornment(element.into()));
    self
  }

  /// A trailing element built for the state it is drawn in; see
  /// [`leading_with`](Self::leading_with).
  pub fn trailing_with<E>(mut self, build: impl Fn(&SelectAdornmentState) -> E + Send + Sync + 'static) -> Self
  where
    E: Into<Element>,
  {
    self.trailing = Some(Arc::new(move |state| build(state).into()));
    self
  }

  /// A short text at the end of the row, after the trailing element: a
  /// note such as "beta", styled by `SelectStyle::option_hint`. The closed
  /// field does not show it.
  pub fn hint(mut self, hint: impl Into<Arc<str>>) -> Self {
    self.hint = Some(hint.into());
    self
  }

  /// Starts a group of options at this one: the menu draws the separator
  /// (`SelectStyle::separator`) above it, unless it is the first row, and
  /// `label` over it (`SelectStyle::group_label`) unless the label is empty.
  /// The options after it are in the group until another starts one.
  pub fn group(mut self, label: impl Into<Arc<str>>) -> Self {
    self.group = Some(label.into());
    self
  }

  /// The typography role the option's label is drawn in, in place of its row's: a role of the theme, which sets
  /// the family, the size, the weight and the line's height at once. The closed field draws the label so too
  /// while the option is the selected one. The color, the row's height and what the row looks like under the
  /// pointer, selected and disabled stay the select's; so do the detail line and the hint.
  ///
  /// ```
  /// use lurq::{app::theme::TypographyStyle, components::SelectOption};
  ///
  /// let inherit = SelectOption::new("", "The default of the parent").typography(TypographyStyle::Caption);
  /// ```
  pub fn typography(mut self, role: impl Into<TypographyStyle>) -> Self {
    self.typography = Some(role.into());
    self
  }

  /// The font family the option's label is drawn in, in place of its row's: one of the theme's two, or one by
  /// name. A sentence in prose among code identifiers drawn in the mono family says `FontFamily::Sans`. Over the
  /// family of a [`typography`](Self::typography) role where the option has both; otherwise as that says.
  ///
  /// ```
  /// use lurq::{components::SelectOption, ui::FontFamily};
  ///
  /// let options = [
  ///   SelectOption::new("", "The default of the parent").font_family(FontFamily::Sans),
  ///   SelectOption::new("fira-code", "fira-code"),
  /// ];
  /// ```
  pub fn font_family(mut self, family: impl Into<FontFamily>) -> Self {
    self.family = Some(family.into());
    self
  }

  /// What the option says in a tooltip: its whole label where the list cuts it with an ellipsis, or more than
  /// its label says. The tooltip stands beside the open list, level with the option, at the list's end side or
  /// at its start side where there is no room, and covers no other option. It shows after a tooltip's usual wait
  /// while the pointer rests on the option, and after the arrow keys, Home, End or a letter typed put the
  /// highlight on it; an option that cannot be chosen shows it under the pointer alone. Tooling reads it as what
  /// describes the option. An empty text is no tooltip.
  ///
  /// ```
  /// use lurq::components::SelectOption;
  ///
  /// let path = "packages/renderer/src/passes/shadow_cascade.rs";
  /// let option = SelectOption::new(path, path).tooltip(path);
  /// ```
  pub fn tooltip(mut self, text: impl Into<Arc<str>>) -> Self {
    let text = text.into();
    self.tooltip = (!text.is_empty()).then_some(text);
    self
  }

  /// Whether its [`tooltip`](Self::tooltip) shows only while the open list cuts its label with an ellipsis: a long
  /// branch's name said whole, and a short one that fits not said again. Off unless told: the tooltip shows whether
  /// the label is cut or not. Tooling reads the tooltip as what describes the option either way. An option of a
  /// [`Listbox`](crate::ui::Listbox) is told the same, and its tooltip waits for the listbox to cut its label.
  ///
  /// ```
  /// use lurq::components::SelectOption;
  ///
  /// let path = "packages/renderer/src/passes/shadow_cascade.rs";
  /// let option = SelectOption::new(path, path).tooltip(path).tooltip_when_cut(true);
  /// ```
  pub fn tooltip_when_cut(mut self, when_cut: bool) -> Self {
    self.tooltip_when_cut = when_cut;
    self
  }

  pub fn disabled(mut self, disabled: bool) -> Self {
    self.disabled = disabled;
    self
  }

  /// Whether the open list leaves the option out: what is typed in the list's search row ([`Select::search`])
  /// does not match it. It is an option still: the field shows its label while it is chosen, and it keeps its
  /// place among the others, so the highlight and what is chosen stay on the options they were on. The arrow
  /// keys, Home, End and the letters typed pass over it, and a group none of whose options is shown has no label
  /// in the list.
  ///
  /// ```
  /// use lurq::components::SelectOption;
  ///
  /// let typed = "ma";
  /// let options = ["main", "develop"].map(|branch| SelectOption::new(branch, branch).hidden(!branch.contains(typed)));
  /// ```
  pub fn hidden(mut self, hidden: bool) -> Self {
    self.hidden = hidden;
    self
  }

  /// Whether the option is drawn faded beside the others, as one that cannot be chosen is, while a press and the
  /// keys still choose it: a value that is there to be picked but is secondary, an archived item in a filter, an
  /// item from an older source (issue #373). It is said to be so to nothing that reads the tree: it is an option as
  /// any other. A disabled option is drawn as disabled whether faded or not.
  ///
  /// ```
  /// use lurq::components::SelectOption;
  ///
  /// let options = [("Q4 plan", false), ("Q3 plan (archived)", true)]
  ///   .map(|(name, archived)| SelectOption::new(name, name).faded(archived));
  /// ```
  pub fn faded(mut self, faded: bool) -> Self {
    self.faded = faded;
    self
  }

  /// Where the label gives way with an ellipsis where its row has no room for it: at its end, the default, at its
  /// start or in its middle (issue #371), in the open list and in the closed field while it is chosen. A
  /// [`TextOverflow::Clip`] is taken as the end.
  ///
  /// ```
  /// use lurq::components::{SelectOption, TextOverflow};
  ///
  /// let path = "module/customer-billing-portal-v2-2";
  /// let option = SelectOption::new(path, path).label_overflow(TextOverflow::ElipsisMiddle);
  /// ```
  pub fn label_overflow(mut self, overflow: TextOverflow) -> Self {
    self.label_overflow = cut_with_ellipsis(overflow);
    self
  }

  /// Where the second line ([`detail`](Self::detail)) gives way with an ellipsis: at its end, the default, at its
  /// start or in its middle. A [`TextOverflow::Clip`] is taken as the end.
  ///
  /// ```
  /// use lurq::components::{SelectOption, TextOverflow};
  ///
  /// let option = SelectOption::new("lurq", "lurq")
  ///   .detail("H:/projects/lurq/.claude/worktrees/issues-371-381")
  ///   .detail_overflow(TextOverflow::ElipsisStart);
  /// ```
  pub fn detail_overflow(mut self, overflow: TextOverflow) -> Self {
    self.detail_overflow = cut_with_ellipsis(overflow);
    self
  }

  /// Where the label and the second line give way with an ellipsis, for a list that draws its options itself.
  pub(crate) fn overflows(&self) -> (TextOverflow, TextOverflow) {
    (self.label_overflow, self.detail_overflow)
  }

  /// Whether it is drawn faded while it can be chosen ([`faded`](Self::faded)).
  pub fn is_faded(&self) -> bool {
    self.faded
  }

  /// The option with its value made another: the same label, detail, elements, hint, group, type and disabled.
  pub(crate) fn map<U>(self, value: impl FnOnce(T) -> U) -> SelectOption<U> {
    SelectOption {
      value: value(self.value),
      label: self.label,
      detail: self.detail,
      leading: self.leading,
      trailing: self.trailing,
      hint: self.hint,
      group: self.group,
      typography: self.typography,
      family: self.family,
      tooltip: self.tooltip,
      tooltip_when_cut: self.tooltip_when_cut,
      suffix: self.suffix,
      icon: self.icon,
      detail_family: self.detail_family,
      disabled: self.disabled,
      hidden: self.hidden,
      faded: self.faded,
      label_overflow: self.label_overflow,
      detail_overflow: self.detail_overflow,
    }
  }

  /// The value the option sets.
  pub fn value(&self) -> &T {
    &self.value
  }

  /// What the option is called: the text of its row, and of the closed field while it is selected.
  pub fn label(&self) -> &str {
    &self.label
  }

  /// The label of the group the option starts, where it starts one.
  pub fn starts_group(&self) -> Option<&str> {
    self.group.as_deref()
  }

  pub fn is_disabled(&self) -> bool {
    self.disabled
  }

  /// Whether the open list leaves it out ([`hidden`](Self::hidden)).
  pub fn is_hidden(&self) -> bool {
    self.hidden
  }

  /// The type its label is drawn in over its row's, read from `theme`: `None` where it has none of its own.
  pub(crate) fn own_type(&self, theme: &Theme) -> Option<OptionType> {
    (self.typography.is_some() || self.family.is_some()).then(|| OptionType {
      theme: theme.clone(),
      role: self.typography,
      family: self.family.clone(),
    })
  }

  /// The type of its own as a patch of a part's text, for a list that draws its options itself: a listbox.
  pub(crate) fn text_patch(&self) -> Option<crate::ui::TextPatch> {
    (self.typography.is_some() || self.family.is_some()).then(|| crate::ui::TextPatch {
      role: self.typography,
      family: self.family.clone(),
      ..crate::ui::TextPatch::default()
    })
  }

  /// What it holds besides its label that the engine's list draws: `None` where it holds none of it.
  fn more(&self, theme: &Theme) -> Option<OptionMore> {
    (self.suffix.is_some() || self.icon.is_some() || self.detail_family.is_some()).then(|| OptionMore {
      suffix: self.suffix.clone(),
      icon: self.icon.clone(),
      detail_type: self.detail_family.clone().map(|family| OptionType {
        theme: theme.clone(),
        role: None,
        family: Some(family),
      }),
    })
  }

  /// What it says in a tooltip, for a list that draws its options itself.
  pub(crate) fn tooltip_text(&self) -> Option<&Arc<str>> {
    self.tooltip.as_ref()
  }

  /// Whether its tooltip shows only while its label is cut, for a list that draws its options itself.
  pub(crate) fn tooltip_only_when_cut(&self) -> bool {
    self.tooltip_when_cut
  }

  /// Its second line, for a list that draws its options itself: a listbox.
  pub(crate) fn detail_text(&self) -> Option<&Arc<str>> {
    self.detail.as_ref()
  }

  /// Its short text at the end, for a list that draws its options itself.
  pub(crate) fn hint_text(&self) -> Option<&Arc<str>> {
    self.hint.as_ref()
  }

  /// Its elements before and after the label, built for `state`, for a list that draws its options itself.
  pub(crate) fn adornments(&self, state: &SelectAdornmentState) -> (Option<Element>, Option<Element>) {
    (
      self.leading.as_ref().map(|build| build(state)),
      self.trailing.as_ref().map(|build| build(state)),
    )
  }
}

/// An adornment that draws a copy of `element` in every state.
fn fixed_adornment(element: Element) -> SelectAdornment {
  // An element is `Send` but not `Sync`; the lock makes the builder both.
  let element = std::sync::Mutex::new(element);
  Arc::new(move |_| element.lock().unwrap().clone())
}

impl<T, L> From<(T, L)> for SelectOption<T>
where
  L: Into<Arc<str>>,
{
  fn from((value, label): (T, L)) -> Self {
    Self::new(value, label)
  }
}

/// A native, generic dropdown select. Single-select binds a `Signal<T>`;
/// multi-select binds a `Signal<Vec<T>>`. Options pair a value with a label;
/// the selected value(s) are derived by comparing the bound signal against the
/// option values each render, so the control stays in sync reactively.
///
/// It is the engine's select, which [`ui::Select`](crate::ui::Select), [`ui::Combobox`](crate::ui::Combobox) and
/// [`ui::MultiSelect`](crate::ui::MultiSelect) dress with the design system's recipes: an app normally wants one of
/// them. This one is drawn in a [`SelectStyle`](crate::node::SelectStyle), whose colors come from the theme
/// through the recipe the theme keeps for it.
pub struct Select<T>
where
  T: SignalValue,
  Vec<T>: SignalValue,
{
  node: Box<Node>,
  binding: Binding<T>,
  options: Vec<SelectOption<T>>,
  placeholder: Option<Arc<str>>,
  style: SelectStyle,
  trigger: Option<Arc<dyn Fn(SelectTriggerState) -> Element + Send + Sync>>,
  outside_press: OutsidePress,
  combobox: Option<TextInput>,
  free_text: bool,
  status: Option<SelectAdornment>,
  search: Option<Element>,
  value_ref: Option<ElementRef>,
}

#[derive(Clone)]
pub struct SelectTriggerState {
  /// The selected option's leading element, or its icon in the field's look where it has no element; `None` in a
  /// multi-select.
  pub leading: Option<Element>,
  /// The selected option's trailing element; `None` in a multi-select.
  pub trailing: Option<Element>,
  pub label: Option<Arc<str>>,
  /// The one selected option's suffix ([`SelectOption::suffix`]), which the default trigger draws after the label.
  pub suffix: Option<Arc<str>>,
  pub placeholder: Option<Arc<str>>,
  pub selected_labels: Vec<Arc<str>>,
  pub selected_count: usize,
  pub multiple: bool,
  /// The text input of a combobox ([`Select::combobox`]), for the trigger to place: `None` in a plain select.
  pub input: Option<Element>,
  /// The type of its own the one selected option's label is drawn in, where it has one: what the default trigger
  /// draws `label` in.
  pub(crate) label_type: Option<OptionType>,
  /// Where the one selected option's label gives way ([`SelectOption::label_overflow`]).
  pub(crate) label_overflow: TextOverflow,
  /// What refers to the text the default trigger draws the label in ([`Select::value_ref`]).
  pub(crate) value_ref: Option<ElementRef>,
}

impl<T> Select<T>
where
  T: Clone + PartialEq + Send + Sync + 'static + SignalValue,
  Vec<T>: SignalValue,
{
  pub fn new(value: Signal<T>) -> Self {
    Self {
      node: Box::new(Node::select()),
      binding: Binding::Single(value),
      options: Vec::new(),
      placeholder: None,
      style: SelectStyle::new(),
      trigger: None,
      outside_press: OutsidePress::default(),
      combobox: None,
      free_text: false,
      status: None,
      search: None,
      value_ref: None,
    }
  }

  pub fn multiple(value: Signal<Vec<T>>) -> Self {
    Self {
      node: Box::new(Node::select()),
      binding: Binding::Multiple(value),
      options: Vec::new(),
      placeholder: None,
      style: SelectStyle::new(),
      trigger: None,
      outside_press: OutsidePress::default(),
      combobox: None,
      free_text: false,
      status: None,
      search: None,
      value_ref: None,
    }
  }

  /// The options, as `(value, label)` tuples or [`SelectOption`]s.
  pub fn options(mut self, options: impl IntoIterator<Item = impl Into<SelectOption<T>>>) -> Self {
    self.options = options.into_iter().map(Into::into).collect();
    self
  }

  pub fn placeholder(mut self, placeholder: impl Into<Arc<str>>) -> Self {
    self.placeholder = Some(placeholder.into());
    self
  }

  pub fn style(mut self, style: SelectStyle) -> Self {
    self.style = style;
    self
  }

  pub fn style_with(mut self, f: impl FnOnce(SelectStyle) -> SelectStyle) -> Self {
    self.style = f(SelectStyle::new());
    self
  }

  pub fn trigger<R>(mut self, f: impl Fn(SelectTriggerState) -> R + Send + Sync + 'static) -> Self
  where
    R: Into<Element>,
  {
    self.trigger = Some(Arc::new(move |state| f(state).into()));
    self
  }

  pub fn width(mut self, width: impl Into<crate::node::dimension::Dimension>) -> Self {
    self.update_node(|node| crate::node::NodeUpdate::width(node, width));
    self
  }

  fn update_node(&mut self, f: impl FnOnce(&mut Node)) {
    f(&mut self.node);
  }

  pub fn height(mut self, height: impl Into<crate::node::dimension::Dimension>) -> Self {
    self.update_node(|node| crate::node::NodeUpdate::height(node, height));
    self
  }

  pub fn tab_index(mut self, tab_index: i32) -> Self {
    self.update_node(|node| crate::node::NodeUpdate::tab_index(node, tab_index));
    self
  }

  /// `false` keeps the select from taking focus, by click, Tab or request.
  pub fn focusable(mut self, focusable: bool) -> Self {
    self.update_node(|node| crate::node::NodeUpdate::focusable(node, focusable));
    self
  }

  /// Whether the press outside the open menu that closes it also reaches the
  /// element under the pointer. Defaults to [`OutsidePress::Consume`]: the
  /// press only closes the menu, and the select keeps focus. A press on
  /// another dropdown's trigger, such as another select, is delivered either
  /// way and opens that dropdown.
  pub fn outside_press(mut self, outside_press: OutsidePress) -> Self {
    self.outside_press = outside_press;
    self
  }

  /// Makes the select a combobox: a select a person types in. `input` is in its trigger
  /// ([`SelectTriggerState::input`]) and takes the focus a press anywhere on the select gives; the select itself is no
  /// stop of Tab. A press opens the list and leaves it open. Typing opens it too, with the first option that can be
  /// chosen highlighted once the app has given the options what was typed filters (it reads the input's signal in its
  /// render). While the focus is in the input, Down and Up open the list or move the highlight, Alt+Down opens it with
  /// nothing highlighted and Alt+Up closes it, Enter chooses the highlighted option, Escape closes the list and a
  /// second Escape clears what was typed, and Tab closes the list and goes on. The other keys are the input's: the
  /// caret's Home and End, a Space typed. Choosing an option of a single combobox puts its label in the input; a
  /// multiple one keeps the list open and the input as it is.
  pub fn combobox(mut self, input: TextInput) -> Self {
    self.combobox = Some(input);
    self
  }

  /// Whether what is typed in a combobox may be no option's label: typing highlights nothing then, and Enter with
  /// nothing highlighted closes the list and is left to the input and the app.
  pub fn free_text(mut self, free_text: bool) -> Self {
    self.free_text = free_text;
    self
  }

  /// A row the open list draws after its options, which cannot be chosen: what it says while it has no options ("No
  /// results"), or while more are loading.
  pub fn status(mut self, row: impl Into<Element>) -> Self {
    self.status = Some(fixed_adornment(row.into()));
    self
  }

  /// A row the open list holds over its options, which does not scroll with them, with a text input in it that is
  /// typed in to filter the list: the first text input of `row`. The input has the focus while the list is open,
  /// whatever had it before, and gives it back as the list closes: to the select, or to what had it where the
  /// select takes none. While the focus is in it, Down and Up move the highlight, Enter chooses the highlighted
  /// option, Escape closes the list, and Tab closes it and goes on from the select; the other keys are the
  /// input's. An edit of it highlights the first option that can be chosen once the app has given the options
  /// what was typed leaves: it reads the input's signal in its render and hides the others
  /// ([`SelectOption::hidden`]). What was typed is taken away as the list closes. A `row` with no text input in it
  /// is not drawn.
  ///
  /// ```
  /// use lurq::{
  ///   components::{Select, SelectOption, TextInput},
  ///   core::Signal,
  /// };
  ///
  /// let (branch, typed) = (Signal::new("main"), Signal::new(String::new()));
  /// let shown = |name: &str| name.contains(typed.get().as_str());
  /// let select = Select::new(branch)
  ///   .options(["main", "develop"].map(|name| SelectOption::new(name, name).hidden(!shown(name))))
  ///   .search(TextInput::new(typed.clone()).single_line().placeholder("Find a branch"));
  /// ```
  pub fn search(mut self, row: impl Into<Element>) -> Self {
    self.search = Some(row.into());
    self
  }

  /// Refers to the text the default trigger draws the chosen label in, once it is laid out: whether the last layout
  /// cut it ([`ElementRef::text_cut`]), for a tooltip that says it whole (`Tooltip::when_cut`). A trigger of the
  /// app's own ([`trigger`](Self::trigger)) and a combobox's input draw no such text, and leave it unset.
  pub fn value_ref(mut self, value_ref: ElementRef) -> Self {
    self.value_ref = Some(value_ref);
    self
  }

  pub fn ref_element(mut self, element_ref: impl Into<ElementRef>) -> Self {
    self.update_node(|node| crate::node::NodeUpdate::ref_element(node, element_ref));
    self
  }

  #[cfg(feature = "form")]
  pub fn name(mut self, name: impl Into<Arc<str>>) -> Self {
    self.update_node(|node| crate::node::NodeUpdate::name(node, name));
    self
  }

  fn finalize(mut self) -> Node {
    // What an option has of its own, a type or a tooltip, is drawn in the theme the style's parts were resolved
    // in, or, with a style no recipe gave, in the theme of what is being rendered here.
    let own = |option: &SelectOption<T>| {
      option.typography.is_some()
        || option.family.is_some()
        || option.tooltip.is_some()
        || option.icon.is_some()
        || option.detail_family.is_some()
    };
    if self.style.theme.is_none() && self.options.iter().any(own) {
      self.style.theme = Some(crate::ui::theme::current_theme());
    }
    let labels: Vec<Arc<str>> = self.options.iter().map(|option| option.label.clone()).collect();
    let details: Vec<Option<Arc<str>>> = self.options.iter().map(|option| option.detail.clone()).collect();
    let disabled: Vec<bool> = self.options.iter().map(|option| option.disabled).collect();
    // What the open list leaves out: nothing is kept for a list that shows every option.
    let hidden: Vec<bool> = match self.options.iter().any(|option| option.hidden) {
      true => self.options.iter().map(|option| option.hidden).collect(),
      false => Vec::new(),
    };
    // Where each option's lines give way, where any does elsewhere than at its end.
    let overflows: Vec<(TextOverflow, TextOverflow)> = match self
      .options
      .iter()
      .any(|option| option.overflows() != (TextOverflow::Elipsis, TextOverflow::Elipsis))
    {
      true => self.options.iter().map(SelectOption::overflows).collect(),
      false => Vec::new(),
    };
    // What the open list draws faded: nothing is kept for a list that draws none so.
    let faded: Vec<bool> = match self.options.iter().any(|option| option.faded) {
      true => self.options.iter().map(|option| option.faded).collect(),
      false => Vec::new(),
    };
    let hints: Vec<Option<Arc<str>>> = self.options.iter().map(|option| option.hint.clone()).collect();
    let groups: Vec<Option<Arc<str>>> = self.options.iter().map(|option| option.group.clone()).collect();
    let tooltips: Vec<Option<Arc<str>>> = if self.options.iter().any(|option| option.tooltip.is_some()) {
      self.options.iter().map(|option| option.tooltip.clone()).collect()
    } else {
      Vec::new()
    };
    let tooltips_when_cut: Vec<bool> = match tooltips.is_empty() {
      true => Vec::new(),
      false => self.options.iter().map(|option| option.tooltip_when_cut).collect(),
    };
    let types: Vec<Option<OptionType>> = if self
      .options
      .iter()
      .any(|option| option.typography.is_some() || option.family.is_some())
    {
      let theme = self.style.theme.clone().unwrap_or_else(crate::ui::theme::current_theme);
      self.options.iter().map(|option| option.own_type(&theme)).collect()
    } else {
      Vec::new()
    };
    // What few options have: none of it is kept for a list of plain options.
    let more: Vec<Option<OptionMore>> = {
      let theme = self.style.theme.clone().unwrap_or_else(crate::ui::theme::current_theme);
      let more: Vec<_> = self.options.iter().map(|option| option.more(&theme)).collect();
      if more.iter().any(Option::is_some) {
        more
      } else {
        Vec::new()
      }
    };
    let mut leading = Vec::with_capacity(self.options.len());
    let mut trailing = Vec::with_capacity(self.options.len());
    let mut values = Vec::with_capacity(self.options.len());
    for option in self.options {
      leading.push(option.leading);
      trailing.push(option.trailing);
      values.push(option.value);
    }

    let (selected, multiple, on_change, binding) = match self.binding {
      Binding::Single(signal) => {
        let binding = signal.id();
        let current = signal.get();
        let selected: Vec<usize> = values.iter().position(|value| *value == current).into_iter().collect();
        let option_values = values.clone();
        let on_change: SelectChangeCallback = Arc::new(move |index| {
          if let Some(value) = option_values.get(index) {
            signal.set(value.clone());
          }
        });
        (selected, false, on_change, binding)
      }
      Binding::Multiple(signal) => {
        let binding = signal.id();
        let current = signal.get();
        let selected: Vec<usize> = values
          .iter()
          .enumerate()
          .filter(|(_, value)| current.contains(value))
          .map(|(index, _)| index)
          .collect();
        let option_values = values.clone();
        let on_change: SelectChangeCallback = Arc::new(move |index| {
          if let Some(value) = option_values.get(index) {
            signal.update(|current| {
              if let Some(position) = current.iter().position(|existing| existing == value) {
                current.remove(position);
              } else {
                current.push(value.clone());
              }
            });
          }
        });
        (selected, true, on_change, binding)
      }
    };
    let selected_labels: Vec<Arc<str>> = selected
      .iter()
      .filter_map(|index| labels.get(*index).cloned())
      .collect();
    let label = match selected_labels.as_slice() {
      [] => self.placeholder.clone(),
      [label] => Some(label.clone()),
      many => {
        let locale = crate::ui::current_locale();
        Some(Arc::from(locale.count(&locale.common.selected, many.len())))
      }
    };
    let single = match (multiple, selected.as_slice()) {
      (false, [index]) => Some(*index),
      _ => None,
    };
    let field = SelectAdornmentState {
      selected: true,
      highlighted: false,
      disabled: single.is_some_and(|index| disabled[index]),
      in_field: true,
      text_color: self.style.resolved_trigger(false, false, false).text_color,
    };
    let adornment = |slots: &[Option<SelectAdornment>]| {
      let build = slots.get(single?)?.as_ref()?;
      Some(build(&field))
    };
    let chosen = single.and_then(|index| more.get(index)).and_then(Option::as_ref);
    // The chosen option's icon, in the field's look over the list's, where it has no element of its own before it.
    let icon = chosen.and_then(|more| more.icon.as_ref()).and_then(|name| {
      let theme = self.style.theme.clone().unwrap_or_else(crate::ui::theme::current_theme);
      let look = self.style.layout.icon.merged(&self.style.layout.value_icon);
      look
        .build(name, field.text_color.as_ref(), &theme)
        .map(Element::from_node)
    });
    let suffix = chosen.and_then(|more| more.suffix.clone());
    // The select's state, which a combobox's input holds without keeping it alive.
    let state = (*self.node).clone_select_state();
    let combobox = self.combobox.map(|input| {
      let node = Element::from(input).into_node();
      combobox_input(node, state.as_ref(), labels.len())
    });
    let combobox_state = combobox.as_ref().and_then(|(_, input)| input.clone());
    // The label the trigger shows is one option's where one is selected: it is drawn in that option's type.
    let label_type = match selected.as_slice() {
      [index] => types.get(*index).cloned().flatten(),
      _ => None,
    };
    let label_overflow = match selected.as_slice() {
      [index] => overflows.get(*index).map_or(TextOverflow::Elipsis, |(label, _)| *label),
      _ => TextOverflow::Elipsis,
    };
    let trigger_state = SelectTriggerState {
      label_overflow,
      label_type,
      value_ref: self.value_ref,
      leading: adornment(&leading).or(icon),
      trailing: adornment(&trailing),
      suffix,
      label,
      placeholder: self.placeholder.clone(),
      selected_count: selected.len(),
      selected_labels,
      multiple,
      input: combobox.map(|(node, _)| Element::from_node(node)),
    };
    let trigger = self
      .trigger
      .map(|render| render(trigger_state.clone()).into_node())
      .unwrap_or_else(|| default_trigger(trigger_state, &self.style));

    if let (Some(state), Some(input)) = (&state, combobox_state) {
      state.set_combobox(input, self.free_text);
    }
    if let Some(state) = &state {
      state.set_status(self.status);
      state.set_hidden(hidden);
      state.set_faded(faded);
      state.set_overflows(overflows);
      state.set_search(self.search.and_then(|row| search_row(row.into_node(), state)));
    }
    (*self.node)
      .with_tag_name(Arc::from("Select"))
      .with_children([trigger])
      .select_labels(labels)
      .select_options_meta(details, disabled)
      .select_option_extras(hints, groups)
      .select_option_types(types)
      .select_option_tooltips(tooltips, tooltips_when_cut)
      .select_option_more(more)
      .select_option_adornments(leading, trailing)
      .select_selected(selected)
      .select_multiple(multiple)
      .select_placeholder(self.placeholder)
      .select_style(self.style)
      .select_on_change(on_change)
      .select_binding(binding)
      .select_outside_press(self.outside_press)
  }
}

fn default_trigger(state: SelectTriggerState, style: &SelectStyle) -> Node {
  let trigger = style.resolved_trigger(false, false, false);
  let is_placeholder = state.selected_count == 0;
  let text = state.label.unwrap_or_default();
  // A combobox's input is where the label is: it shows what is typed, and the placeholder while that is nothing.
  let drawn = state.input.is_none();
  let mut text_node = match state.input {
    Some(input) => input.into_node(),
    None => {
      // The chosen option's label gives way where it says; the placeholder at its end.
      let overflow = if is_placeholder {
        TextOverflow::Elipsis
      } else {
        state.label_overflow
      };
      match (is_placeholder, style.placeholder_text.as_ref()) {
        (true, Some(text_style)) => Node::text_styled(&text, text_style.clone()),
        _ => trigger.label_node(&text, state.label_type.as_ref()),
      }
      .text_wrap(false)
      .text_overflow(overflow)
    }
  }
  .min_width(0.0);
  if drawn && let Some(value_ref) = state.value_ref {
    text_node = text_node.ref_element(value_ref);
  }
  // The chosen option's suffix follows its label and stays whole: the label gives way before it.
  let text_node = match state.suffix.filter(|_| drawn && !is_placeholder) {
    Some(suffix) => {
      let mut part = trigger.clone();
      part.merge_from(&style.layout.suffix);
      let suffix = part.text_node(&suffix).text_wrap(false).flex_shrink(0.0);
      Node::row(
        style.layout.suffix_gap,
        Alignment::Center,
        vec![text_node.flex_shrink(1.0), suffix],
      )
      .min_width(0.0)
      .flex(1.0)
    }
    None => text_node.flex(1.0),
  };

  let chevron = match &style.chevron_open {
    Some(open_icon) => Node::stack(
      StackAlignment::Center,
      vec![
        with_chevron_role(chevron_node(&style.chevron, &trigger, style), false),
        with_chevron_role(chevron_node(open_icon, &trigger, style), true),
      ],
    ),
    None => chevron_node(&style.chevron, &trigger, style),
  };

  let content = if state.leading.is_none() && state.trailing.is_none() {
    text_node
  } else {
    let slot = |element: Element| element.into_node().flex_shrink(0.0);
    let children = state
      .leading
      .map(slot)
      .into_iter()
      .chain([text_node])
      .chain(state.trailing.map(slot))
      .collect();
    Node::row(style.option_adornment_gap, Alignment::Center, children)
      .min_width(0.0)
      .flex(1.0)
  };

  Node::row(style.trigger_gap, Alignment::Center, vec![content, chevron])
    .justify(Justify::Start)
    .width(Dimension::Pct(100.0))
}

/// A combobox's text input, with what makes it the combobox's: an edit opens the list, and the keys of
/// [`Select::combobox`] move through it while the input has the focus. Returns the input's state too, which the
/// select holds.
fn combobox_input(mut input: Node, select: Option<&SelectState>, options: usize) -> (Node, Option<TextInputState>) {
  let text = match input.node_kind() {
    NodeKind::TextInput { state, .. } => Some(state.clone()),
    _ => None,
  };
  let (Some(select), Some(text)) = (select, text) else {
    return (input, None);
  };
  // The input holds the select without keeping it: the select holds the input.
  let typed = select.downgrade();
  NodeUpdate::on_input(&mut input, move |event: TextInputEvent| {
    if !event.default_prevented()
      && let Some(select) = typed.upgrade()
    {
      select.typed();
    }
  });
  let (keyed, field) = (select.downgrade(), text.downgrade());
  NodeUpdate::on_key_down(&mut input, move |event: KeyboardEvent| {
    if !event.focus_within || event.composing || event.ctrl || event.meta {
      return;
    }
    let (Some(select), Some(field)) = (keyed.upgrade(), field.upgrade()) else {
      return;
    };
    if combobox_key(&select, &field, &event, options) {
      event.prevent_default();
    }
  });
  (input, Some(text))
}

/// The search row of a select's list with what makes it the list's: its first text input is referred to, for the
/// focus the list gives it, and an edit of it highlights the first option what was typed leaves. `None` for a row
/// with no text input in it.
fn search_row(mut row: Node, select: &SelectState) -> Option<Search> {
  fn text_input(node: &mut Node) -> Option<&mut Node> {
    if matches!(node.node_kind(), NodeKind::TextInput { .. }) {
      return Some(node);
    }
    node.children.iter_mut().find_map(text_input)
  }
  let input = text_input(&mut row)?;
  let NodeKind::TextInput { state, .. } = input.node_kind() else {
    return None;
  };
  let text = state.clone();
  let input_ref = input.element_ref.clone().unwrap_or_default();
  NodeUpdate::ref_element(input, input_ref.clone());
  // The input holds the select without keeping it: the select holds the input.
  let typed = select.downgrade();
  NodeUpdate::on_input(input, move |event: TextInputEvent| {
    if !event.default_prevented()
      && let Some(select) = typed.upgrade()
    {
      select.typed();
    }
  });
  Some(Search {
    row: fixed_adornment(Element::from_node(row)),
    input_ref,
    input: text,
  })
}

/// What a key does in a combobox whose input has the focus; whether it took the key from the input.
fn combobox_key(select: &SelectState, input: &TextInputState, event: &KeyboardEvent, options: usize) -> bool {
  let open = select.is_open();
  match event.key.as_str() {
    "ArrowDown" if event.alt => {
      select.set_open(true);
      true
    }
    "ArrowUp" if event.alt => {
      select.set_open(false);
      true
    }
    "ArrowDown" | "ArrowUp" => {
      let forward = event.key == "ArrowDown";
      match (open, select.highlighted()) {
        (true, Some(_)) => select.move_highlight(if forward { 1 } else { -1 }),
        // Open with nothing highlighted, the first move lands on the first option, or from the end on the last.
        (true, None) => select.highlight_edge(!forward),
        (false, _) if options > 0 => select.open_with_highlight_from(forward),
        (false, _) => select.set_open(true),
      }
      true
    }
    "Enter" if open => match select.highlighted() {
      Some(index) => {
        select.commit(index);
        true
      }
      None => {
        select.set_open(false);
        // What is typed is the input's and the app's: a value of its own, or a form sent.
        false
      }
    },
    "Escape" if open => {
      select.set_open(false);
      true
    }
    // A second Escape clears what was typed, as an edit, which the input's handlers hear.
    "Escape" if !input.value().is_empty() => {
      input.select_all();
      input.backspace(event);
      // The edit opened the list, as an edit does; clearing leaves it closed.
      select.set_open(false);
      true
    }
    "Tab" if open => {
      select.set_open(false);
      false
    }
    _ => false,
  }
}

/// Tags a chevron for one open state; painting skips it in the other.
fn with_chevron_role(mut node: Node, open: bool) -> Node {
  node.set_synthetic_role(SyntheticNodeRole::SelectChevron { open });
  node
}

fn chevron_node(icon: &SelectIcon, trigger: &crate::node::SelectPartStyle, style: &SelectStyle) -> Node {
  let node = icon.build(
    trigger.text_style(),
    Some(style.chevron_size),
    style.chevron_color.as_ref().or(trigger.text_color.as_ref()),
  );
  if icon.is_plain_text() {
    node.width(Dimension::Px(style.chevron_size + 4.0))
  } else {
    node
  }
}

impl<T> From<Select<T>> for Element
where
  T: Clone + PartialEq + Send + Sync + 'static + SignalValue,
  Vec<T>: SignalValue,
{
  fn from(select: Select<T>) -> Self {
    Element::from_node(select.finalize())
  }
}

/// `overflow` as a select's line takes it: with an ellipsis where it gives way, at its end for a
/// [`TextOverflow::Clip`].
fn cut_with_ellipsis(overflow: TextOverflow) -> TextOverflow {
  match overflow {
    TextOverflow::Clip => TextOverflow::Elipsis,
    cut => cut,
  }
}
