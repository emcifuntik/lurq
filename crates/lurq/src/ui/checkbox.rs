//! A checkbox: a choice that is made or not, among others a form takes at once.

use std::sync::Arc;

use super::{
  icons, names,
  recipe::{Case, Interaction, Name, Recipe, ResolvedPart, ResolvedRecipe, Selector},
  shared::{Choice, Orientation, beside_first_line, control_label, fading, glyph, label_top, pressable},
  switch::own_press,
  theme::{Themed, current_theme},
};
use crate::{
  app::theme::{BorderSize, IconSize, OpacityLevel, PaletteColor, RadiusSize, Theme, TypographyStyle},
  components::{self, Column, Row},
  core::{ElementRef, Signal, SignalValue},
  layout::{Alignment, layout_kind::Justify},
  node::{CursorIcon, Element, border::Border, dimension::Dimension},
};

/// The parts of a checkbox a recipe styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum CheckboxPart {
  /// The box and its label, side by side.
  Root,
  /// What is pressed: the square that holds the mark.
  Box,
  /// The mark in the box: a check while it is checked, a dash while it is indeterminate.
  Indicator,
  /// Its text, beside the box.
  Label,
}

names!(CheckboxPart {
  Root => "root",
  Box => "box",
  Indicator => "indicator",
  Label => "label",
});

/// The states of a checkbox a recipe styles, besides what the pointer and
/// the keyboard do to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum CheckboxState {
  /// It is checked, and not indeterminate.
  Checked,
  /// Some of what it stands for is checked and some is not: a box over a list.
  Indeterminate,
  /// What it holds is wrong: a form says so.
  Invalid,
  /// It takes no input.
  Disabled,
  /// It is pressed as a whole: its root is what is pressed and focused, with the box and the label in it.
  Whole,
}

names!(CheckboxState {
  Checked => "checked",
  Indeterminate => "indeterminate",
  Invalid => "invalid",
  Disabled => "disabled",
  Whole => "whole",
});

/// What builds a checkbox's nodes: a theme's in place of the default one.
pub type CheckboxRenderer = Arc<dyn Fn(CheckboxView) -> Element + Send + Sync>;

/// A checkbox: a choice that is made or not, among others a form takes at
/// once. Send crash reports, keep me signed in, a row of a list picked.
///
/// ```
/// use lurq::ui::Checkbox;
///
/// let reports = Checkbox::new("Send crash reports").checked(true).on_change(|checked| println!("{checked}"));
/// // Bound to the app's signal, which a press turns.
/// # let signed_in = lurq::core::Signal::new(false);
/// let keep = Checkbox::new("Keep me signed in").bind(signed_in);
/// // The box over a list of which some are picked: a press of it picks them all.
/// let all = Checkbox::new("Select all").indeterminate(true);
/// // The box alone, in a row of a table: its label is still what it is called.
/// let row = Checkbox::new("Select blur.rs").label_hidden(true);
/// ```
///
/// A checkbox does not keep whether it is checked: the app says so with
/// [`Checkbox::checked`], and is told of a press with
/// [`Checkbox::on_change`], or binds it to a signal with [`Checkbox::bind`].
/// A press of its label is a press of the checkbox, and a press of either is
/// the checkbox's alone: a row around it that is pressed is not.
/// [`Checkbox::whole`] makes the box and its label one control, its id on the
/// whole. [`Checkbox::mark_only`] draws the box alone, for a row that is
/// pressed as a whole and says it is checked.
pub struct Checkbox {
  label: Arc<str>,
  label_hidden: bool,
  label_wraps: bool,
  whole: bool,
  mark_only: bool,
  checked: bool,
  indeterminate: bool,
  invalid: bool,
  disabled: bool,
  states: Vec<Name>,
  rules: Recipe,
  forced: Option<Interaction>,
  on_change: Vec<Arc<dyn Fn(bool) + Send + Sync>>,
  /// Called as the focus leaves the box: for a form's checkbox, which judges its field then.
  on_leave: Vec<Arc<dyn Fn() + Send + Sync>>,
  // Read only where the engine has forms.
  #[cfg_attr(not(feature = "form"), allow(dead_code))]
  name: Option<Arc<str>>,
  id: Option<Arc<str>>,
  key: Option<Arc<str>>,
  element: Option<ElementRef>,
  focusable: bool,
}

#[lurq_macros::dynamic_component]
impl Checkbox {
  /// A checkbox called `label`, with the label beside it.
  pub fn new(label: &str) -> Self {
    Self {
      focusable: true,
      label: Arc::from(label),
      label_hidden: false,
      label_wraps: false,
      whole: false,
      mark_only: false,
      checked: false,
      indeterminate: false,
      invalid: false,
      disabled: false,
      states: Vec::new(),
      rules: Recipe::new(),
      forced: None,
      on_change: Vec::new(),
      on_leave: Vec::new(),
      name: None,
      id: None,
      key: None,
      element: None,
    }
  }

  /// Whether the checkbox is its box alone. Its label stays what it is called.
  pub fn label_hidden(mut self, hidden: bool) -> Self {
    self.label_hidden = hidden;
    self
  }

  /// Whether the label goes on to more lines within the width the checkbox is given, the box beside its first
  /// line and centered on it: a label that may be long, such as one that names a folder. The checkbox is then no
  /// wider than what holds it. Not unless told: the label is on one line.
  pub fn label_wraps(mut self, wraps: bool) -> Self {
    self.label_wraps = wraps;
    self
  }

  /// Whether the checkbox is checked.
  pub fn checked(mut self, checked: bool) -> Self {
    self.checked = checked;
    self
  }

  /// Checked while `checked` is true, which a press turns. Handlers of [`Checkbox::on_change`] are told of a press
  /// after the signal is set, and not when the app sets it.
  pub fn bind(self, checked: Signal<bool>) -> Self {
    let set = checked.clone();
    let mut bound = self.checked(checked.get());
    bound.on_change.insert(0, Arc::new(move |next| set.set(next)));
    bound
  }

  /// Whether the checkbox is neither checked nor not: some of what it
  /// stands for is checked. It is drawn with a dash, whatever
  /// [`Checkbox::checked`] says, and a press of it asks for checked.
  pub fn indeterminate(mut self, indeterminate: bool) -> Self {
    self.indeterminate = indeterminate;
    self
  }

  /// Whether what the checkbox holds is wrong: its edge is the destructive color.
  pub fn invalid(mut self, invalid: bool) -> Self {
    self.invalid = invalid;
    self
  }

  /// Whether the checkbox takes no input.
  pub fn disabled(mut self, disabled: bool) -> Self {
    self.disabled = disabled;
    self
  }

  /// Puts the checkbox in a state the theme's recipe names, or takes it out.
  pub fn state(mut self, state: impl Into<Name>, on: bool) -> Self {
    let state = state.into();
    self.states.retain(|held| *held != state);
    if on {
      self.states.push(state);
    }
    self
  }

  /// Called on a press, with what the checkbox is to be: checked if it was
  /// not, or if it was indeterminate. A second handler is called after the first.
  pub fn on_change(mut self, handler: impl Fn(bool) + Send + Sync + 'static) -> Self {
    self.on_change.push(Arc::new(handler));
    self
  }

  /// Styles one part of this checkbox over what the theme gives it.
  pub fn style(mut self, part: impl Into<Name>, style: impl FnOnce(super::PartStyle) -> super::PartStyle) -> Self {
    self.rules = self.rules.base(part, style);
    self
  }

  /// Lays rules over the theme's recipe for this checkbox: what the
  /// component it is in says of the checkbox in this place.
  pub fn rules(mut self, rules: &Recipe) -> Self {
    self.rules = self.rules.extend(rules);
    self
  }

  /// Draws the checkbox as it is under the pointer, held down or focused
  /// from the keyboard, with nothing pointing at it: for a gallery or a test.
  pub fn force(mut self, interaction: Option<Interaction>) -> Self {
    self.forced = interaction;
    self
  }

  /// The name the checkbox has in the form it is in: a checked one gives the form `on` under it, as a checkbox of
  /// the engine's does, and one that is not checked gives nothing.
  #[cfg(feature = "form")]
  pub fn name(mut self, name: impl Into<Arc<str>>) -> Self {
    self.name = Some(name.into());
    self
  }

  /// Called as the focus leaves the box: a form's checkbox judges its field then.
  #[cfg_attr(not(feature = "form"), allow(dead_code))]
  pub(crate) fn on_leave(mut self, handler: impl Fn() + Send + Sync + 'static) -> Self {
    self.on_leave.push(Arc::new(handler));
    self
  }

  /// Whether the box and its label are one control: what is pressed,
  /// focused and ringed is the whole of them, one stop of Tab, and its id is
  /// on the whole, the box, its mark and the label named after it (`x-box`,
  /// `x-indicator`, `x-label`). Not unless told: the box is what is pressed,
  /// and has the id.
  pub fn whole(mut self, whole: bool) -> Self {
    self.whole = whole;
    self
  }

  /// Whether the checkbox is its mark alone: the box with its check or its
  /// dash, in the recipe's parts and states, for a row that is pressed as a
  /// whole (a filter's option). It takes no press, no focus and no stop of
  /// Tab, has no label, and is hidden from what reads the tree: the row around
  /// it is the control, and says that it is checked. Its id is on the box, its
  /// check `x-indicator`. Not unless told.
  pub fn mark_only(mut self, mark_only: bool) -> Self {
    self.mark_only = mark_only;
    self
  }

  /// Refers to what is pressed and focused once it is laid out: the box, or
  /// the whole where it is [`whole`](Self::whole). What a screen moves the
  /// focus to, or a popup hangs from. The box where it is
  /// [`mark_only`](Self::mark_only).
  pub fn element_ref(mut self, element: ElementRef) -> Self {
    self.element = Some(element);
    self
  }

  /// The id of the box: what is pressed. The id of the whole where it is
  /// [`whole`](Self::whole).
  pub fn id(mut self, id: impl Into<Arc<str>>) -> Self {
    self.id = Some(id.into());
    self
  }

  /// What tells the checkbox apart from those beside it, where two have one label.
  pub fn key(mut self, key: impl Into<Arc<str>>) -> Self {
    self.key = Some(key.into());
    self
  }

  /// Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus,
  /// by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does
  /// what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts
  /// on, as a toolbar's over an editor.
  pub fn focusable(mut self, focusable: bool) -> Self {
    self.focusable = focusable;
    self
  }

  /// Builds the checkbox in `theme`. Converting a checkbox into an element
  /// does this in the theme of what is being rendered.
  pub fn build(self, theme: &Theme) -> Element {
    let focusable = self.focusable;
    crate::node::focus_scope::focusable_scope(focusable, move || self.build_focusable(theme))
  }

  fn build_focusable(self, theme: &Theme) -> Element {
    let case = Case {
      variant: None,
      size: None,
      density: None,
      breakpoint: super::current_breakpoint(),
      states: self.states.clone(),
    }
    .state(CheckboxState::Checked, self.checked && !self.indeterminate)
    .state(CheckboxState::Indeterminate, self.indeterminate)
    .state(CheckboxState::Invalid, self.invalid)
    .state(CheckboxState::Disabled, self.disabled)
    .state(CheckboxState::Whole, self.whole);
    // Its mark alone, the id is on the box, and the mark in it is a part named after it.
    let recipe = theme.resolve::<Checkbox>(&case, Some(&self.rules));
    let recipe = if self.mark_only {
      recipe.rooted_at(CheckboxPart::Box)
    } else {
      recipe
    };
    let view = CheckboxView {
      label: self.label,
      label_hidden: self.label_hidden,
      label_wraps: self.label_wraps,
      whole: self.whole,
      mark_only: self.mark_only,
      checked: self.checked,
      indeterminate: self.indeterminate,
      invalid: self.invalid,
      disabled: self.disabled,
      recipe: recipe.owned_by(self.id.as_ref()),
      forced: self.forced,
      on_change: self.on_change,
      on_leave: self.on_leave,
      name: self.name,
      id: self.id,
      key: self.key,
      element: self.element,
    };
    match theme.renderer::<Checkbox>() {
      Some(renderer) => renderer(view),
      None => view.render(),
    }
  }
}

impl From<Checkbox> for Element {
  fn from(checkbox: Checkbox) -> Self {
    checkbox.build(&current_theme())
  }
}

/// A checkbox as a renderer sees it: what it was given, the style of its
/// parts, and its behavior ready to be dressed.
pub struct CheckboxView {
  pub label: Arc<str>,
  pub label_hidden: bool,
  /// Whether the label goes on to more lines, the box beside its first line.
  pub label_wraps: bool,
  /// Whether the box and its label are one control, its id on the whole.
  pub whole: bool,
  /// Whether the checkbox is its mark alone, with no press, focus or label.
  pub mark_only: bool,
  pub checked: bool,
  pub indeterminate: bool,
  pub invalid: bool,
  pub disabled: bool,
  /// The style of each part of this checkbox.
  pub recipe: ResolvedRecipe,
  forced: Option<Interaction>,
  on_change: Vec<Arc<dyn Fn(bool) + Send + Sync>>,
  on_leave: Vec<Arc<dyn Fn() + Send + Sync>>,
  #[cfg_attr(not(feature = "form"), allow(dead_code))]
  name: Option<Arc<str>>,
  id: Option<Arc<str>>,
  key: Option<Arc<str>>,
  element: Option<ElementRef>,
}

impl CheckboxView {
  /// The style of a part, as this checkbox is to be drawn.
  pub fn part(&self, part: impl Into<Name>) -> ResolvedPart {
    self.recipe.part(part).forced(self.forced)
  }

  pub fn theme(&self) -> &Theme {
    self.recipe.theme()
  }

  /// What a press does: every handler is told what the checkbox is to be.
  fn press(&self) -> Option<impl Fn() + Send + Sync + Clone + 'static> {
    let (handlers, next) = (self.on_change.clone(), self.indeterminate || !self.checked);
    (!handlers.is_empty() && !self.disabled).then(|| {
      move || {
        for handler in &handlers {
          handler(next);
        }
      }
    })
  }

  /// The checkbox's behavior with the style of its box: the element that is
  /// pressed, focused and disabled, with nothing in it yet. It is a checkbox
  /// to what reads the tree, called by its label, and says whether it is
  /// checked: `mixed` while it is indeterminate.
  pub fn control(&self) -> components::Button {
    self.pressed(CheckboxPart::Box)
  }

  /// The behavior of a checkbox pressed as a whole, with the style of its
  /// root: what is pressed, focused and ringed, with nothing in it yet, the
  /// box and the label to go in it. What [`control`](Self::control) is
  /// otherwise.
  pub fn whole_root(&self) -> components::Button {
    self
      .pressed(CheckboxPart::Root)
      .justify(Justify::Start)
      .align_items(Alignment::Center)
  }

  /// The checkbox's behavior with the style of `part`. A press of it is its own: it does not reach what is around it.
  fn pressed(&self, part: CheckboxPart) -> components::Button {
    let checked = match (self.indeterminate, self.checked) {
      (true, _) => "mixed",
      (false, true) => "true",
      (false, false) => "false",
    };
    let mut control = pressable(&self.part(part), self.disabled)
      .describe("a11y_role", "checkbox")
      .describe("a11y_name", self.label.clone())
      .describe("a11y_checked", checked)
      .on_click(own_press(self.press()));
    // The box is no checkbox of the engine's: it says itself what it gives the form.
    #[cfg(feature = "form")]
    if let Some(name) = &self.name {
      control = control
        .name(name.clone())
        .form_value(self.checked.then(|| Arc::from("on")));
    }
    if !self.on_leave.is_empty() {
      let leave = self.on_leave.clone();
      control = control.on_blur(move || {
        for handler in &leave {
          handler();
        }
      });
    }
    if let Some(id) = &self.id {
      control = control.id(id.clone());
    }
    if let Some(key) = &self.key {
      control = control.key(key.clone());
    }
    if let Some(element) = &self.element {
      control = control.ref_element(element.clone());
    }
    control
  }

  /// The box alone with its mark, in the style of its part: nothing pressed,
  /// focused or read by tooling, its id, its key and its element ref on it.
  /// What [`render`](Self::render) draws where the checkbox is
  /// [`mark_only`](CheckboxView::mark_only).
  pub fn mark_alone(&self) -> Row {
    let mut square = Row::new()
      .align_items(Alignment::Center)
      .justify(Justify::Center)
      .flex_shrink(0.0)
      .part(&self.part(CheckboxPart::Box))
      .describe("a11y_hidden", "true")
      .with_children(self.indicator());
    if let Some(id) = &self.id {
      square = square.id(id.clone());
    }
    if let Some(key) = &self.key {
      square = square.key(key.clone());
    }
    if let Some(element) = &self.element {
      square = square.ref_element(element.clone());
    }
    square
  }

  /// The mark in the box in the style of its part: the theme's dash while
  /// the checkbox is indeterminate, its check while it is checked, and
  /// nothing while it is neither.
  pub fn indicator(&self) -> Option<Element> {
    let name = match (self.indeterminate, self.checked) {
      (true, _) => icons::MINUS,
      (false, true) => icons::CHECK,
      (false, false) => return None,
    };
    Some(glyph(&self.part(CheckboxPart::Indicator), Name::new(name), false))
  }

  /// The label in the style of its part: `None` where it is hidden.
  fn label(&self) -> Option<Row> {
    if self.label_hidden {
      return None;
    }
    let part = self.part(CheckboxPart::Label);
    let wraps = self
      .label_wraps
      .then(|| label_top(&part, &self.part(CheckboxPart::Box)));
    Some(control_label(&part, &self.label, wraps))
  }

  /// Whether the label is shown and goes on to more lines.
  fn wraps(&self) -> bool {
    self.label_wraps && !self.label_hidden
  }

  /// The box as it stands beside the label: held at the label's first line where the label wraps.
  fn beside_label(&self, square: impl Into<Element>) -> Element {
    if self.wraps() {
      beside_first_line(&self.part(CheckboxPart::Label), square).into()
    } else {
      square.into()
    }
  }

  /// How the default renderer builds a checkbox: the box with its mark, and the label beside it; pressed as a whole,
  /// both in what is pressed.
  pub fn render(self) -> Element {
    if self.mark_only {
      return self.mark_alone().into();
    }
    if self.whole {
      let square = Row::new()
        .align_items(Alignment::Center)
        .justify(Justify::Center)
        .part(&self.part(CheckboxPart::Box))
        .with_children(self.indicator());
      let root = self
        .whole_root()
        .child(self.beside_label(square))
        .with_children(self.label());
      return if self.wraps() {
        root
          .align_items(Alignment::Start)
          .max_width(Dimension::Pct(100.0))
          .into()
      } else {
        root.into()
      };
    }
    let mut control = self.control();
    if let Some(indicator) = self.indicator() {
      control = control.child(indicator);
    }
    let mut root = Row::new()
      .align_items(if self.wraps() {
        Alignment::Start
      } else {
        Alignment::Center
      })
      .part(&self.part(CheckboxPart::Root))
      .child(self.beside_label(control));
    if self.wraps() {
      root = root.max_width(Dimension::Pct(100.0));
    }
    if let Some(label) = self.label() {
      root = root.child(label.on_click(own_press(self.press())));
    }
    root.into()
  }
}

/// The inner edge of 1 the box has, in `color`.
fn edge(color: PaletteColor) -> Border {
  Border::inside(BorderSize::Sm, color)
}

impl crate::ui::Styled for Checkbox {
  type Component = Self;

  fn rules(self, rules: &crate::ui::Recipe) -> Self {
    Self::rules(self, rules)
  }

  fn state(self, state: impl Into<crate::ui::Name>, on: bool) -> Self {
    Self::state(self, state, on)
  }
}

impl Themed for Checkbox {
  const NAME: &'static str = "checkbox";
  type Renderer = CheckboxRenderer;

  fn parts() -> crate::ui::Declared {
    CheckboxPart::declared()
  }

  fn states() -> crate::ui::Declared {
    CheckboxState::declared()
  }

  /// The design's checkbox (`pencil/lurq-design-system.pen`, Checkbox): a
  /// box of 16 with the small radius and an inner edge of 1 in the color of
  /// an input's edge, on the background. Checked or indeterminate it is
  /// filled and edged in the primary color, with a check or a dash of 12 in
  /// the color on it. An invalid one is edged in the destructive color; a
  /// disabled one is dimmed with its label, its box muted while it is empty.
  /// Its label is 8 beside it, in the body's type.
  fn recipe() -> Recipe {
    use CheckboxState::{Checked, Disabled, Indeterminate, Invalid};
    use PaletteColor::*;
    let (root, square, indicator, label) = (
      CheckboxPart::Root,
      CheckboxPart::Box,
      CheckboxPart::Indicator,
      CheckboxPart::Label,
    );
    let marked = |s: super::PartStyle| s.background(Primary).border(edge(Primary));
    Recipe::new()
      .base(root, |s| s.gap(8.0).foreground(Foreground))
      .base(square, |s| {
        fading(
          s.square(16.0)
            .radius(RadiusSize::Sm)
            .background(Background)
            .border(edge(Input))
            .cursor(CursorIcon::Pointer),
        )
      })
      .base(indicator, |s| s.square(IconSize::Xs).foreground(PrimaryForeground))
      .base(label, |s| {
        s.typography(TypographyStyle::Body).cursor(CursorIcon::Pointer)
      })
      .focus_visible(square, |s| s.focus_ring())
      .state(Checked, square, marked)
      .state(Indeterminate, square, marked)
      // After the marked box, so that an invalid one that is checked keeps the edge that says so.
      .state(Invalid, square, |s| s.border(edge(Destructive)))
      .state(Disabled, root, |s| s.opacity(OpacityLevel::Disabled))
      .state(Disabled, square, |s| s.background(Muted).cursor(CursorIcon::Default))
      .state(Disabled, label, |s| s.cursor(CursorIcon::Default))
      // A recipe has no case for a state that does not hold: a disabled box that is marked is filled again.
      .when(Selector::new().state(Checked).state(Disabled), square, |s| {
        s.background(Primary)
      })
      .when(Selector::new().state(Indeterminate).state(Disabled), square, |s| {
        s.background(Primary)
      })
      // Pressed as a whole: the root is what the pointer presses and the ring goes round, the box only drawn.
      .state(CheckboxState::Whole, root, |s| s.radius(RadiusSize::Sm).cursor(CursorIcon::Pointer))
      .when(Selector::new().state(CheckboxState::Whole).focus_visible(), root, |s| s.focus_ring())
      .when(Selector::new().state(CheckboxState::Whole).state(Disabled), root, |s| {
        s.cursor(CursorIcon::Default)
      })
  }
}

/// The parts of a group of checkboxes a recipe styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum CheckboxGroupPart {
  /// The group: the checkboxes one under the other, or side by side.
  Root,
  /// What the group says of each checkbox in it: laid over the theme's recipe for a checkbox's root.
  Item,
}

names!(CheckboxGroupPart {
  Root => "root",
  Item => "item",
});

/// The states of a group of checkboxes a recipe styles. One of `Horizontal` and `Vertical` is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum CheckboxGroupState {
  /// Its checkboxes stand side by side.
  Horizontal,
  /// Its checkboxes stand one under the other.
  Vertical,
}

names!(CheckboxGroupState {
  Horizontal => "horizontal",
  Vertical => "vertical",
});

/// The set `checked` with `value` taken out where it is in it, and put at its end where it is not.
pub(crate) fn toggled<T: PartialEq>(mut checked: Vec<T>, value: T) -> Vec<T> {
  match checked.iter().position(|held| *held == value) {
    Some(index) => {
      checked.remove(index);
    }
    None => checked.push(value),
  }
  checked
}

/// What turns a value in the signal a group of any number is bound to, and gives the new set.
pub(crate) type Turn<T> = Arc<dyn Fn(T) -> Vec<T> + Send + Sync>;

/// What turns a value in `signal`: takes it out where the signal has it, puts it at the end where it does not.
pub(crate) fn turning<T: Clone + PartialEq + Send + Sync + 'static>(signal: Signal<Vec<T>>) -> Turn<T>
where
  Vec<T>: SignalValue,
{
  Arc::new(move |value| {
    signal.update(|held| *held = toggled(std::mem::take(held), value));
    signal.get_untracked()
  })
}

/// What a press of a choice of a group of any number does: the signal the group is bound to is set to the new set,
/// and then every handler is told the whole new set. A group the app holds tells the set it would be.
pub(crate) fn toggling<T: Clone + PartialEq + Send + Sync + 'static>(
  value: T,
  checked: &[T],
  bound: Option<Turn<T>>,
  handlers: Vec<Arc<dyn Fn(&[T]) + Send + Sync>>,
) -> impl Fn() + Send + Sync + 'static {
  let checked = checked.to_vec();
  move || {
    let next = match &bound {
      Some(turn) => turn(value.clone()),
      None => toggled(checked.clone(), value.clone()),
    };
    for handler in &handlers {
      handler(&next);
    }
  }
}

/// What builds a group of checkboxes' nodes: a theme's in place of the default one.
pub type CheckboxGroupRenderer = Arc<dyn Fn(CheckboxGroupView) -> Element + Send + Sync>;

/// Checkboxes over one list: those whose values the app holds are checked,
/// and a press of one adds its value or takes it out.
///
/// ```
/// use lurq::{core::Signal, ui::{CheckboxGroup, Choice, Orientation}};
///
/// # fn groups(days: Signal<Vec<u8>>) {
/// let days = CheckboxGroup::new(days, [(1, "Monday"), (2, "Tuesday"), (3, "Wednesday")])
///   .orientation(Orientation::Horizontal)
///   .on_change(|days| println!("{days:?}"));
/// // The app holds it, and is told the whole new set. A choice that cannot be made is drawn, dimmed, and takes
/// // nothing.
/// let scopes = CheckboxGroup::controlled(["read"], [
///   Choice::new("read", "Read"),
///   Choice::new("write", "Write"),
///   Choice::new("admin", "Admin").disabled(true),
/// ], |scopes| println!("{scopes:?}"));
/// # }
/// ```
///
/// Each checkbox is its own stop of Tab, and Space or Enter presses the one
/// the focus is on. A choice's icon is not drawn.
pub struct CheckboxGroup<T = ()> {
  choices: Vec<Choice<T>>,
  checked: Vec<T>,
  bound: Option<Turn<T>>,
  on_change: Vec<Arc<dyn Fn(&[T]) + Send + Sync>>,
  label: Option<Arc<str>>,
  orientation: Orientation,
  invalid: bool,
  disabled: bool,
  states: Vec<Name>,
  rules: Recipe,
  forced: Option<Interaction>,
  id: Option<Arc<str>>,
  key: Option<Arc<str>>,
  focusable: bool,
}

#[lurq_macros::dynamic_component(T = crate::dynamic::DynKey)]
impl<T: Clone + PartialEq + Send + Sync + 'static> CheckboxGroup<T> {
  fn of(checked: Vec<T>, bound: Option<Turn<T>>, choices: impl IntoIterator<Item = impl Into<Choice<T>>>) -> Self {
    Self {
      focusable: true,
      choices: choices.into_iter().map(Into::into).collect(),
      checked,
      bound,
      on_change: Vec::new(),
      label: None,
      orientation: Orientation::Vertical,
      invalid: false,
      disabled: false,
      states: Vec::new(),
      rules: Recipe::new(),
      forced: None,
      id: None,
      key: None,
    }
  }

  /// A group of which the checkboxes whose values the signal has are
  /// checked. A press adds a value to the signal, or takes it out.
  pub fn new(checked: Signal<Vec<T>>, choices: impl IntoIterator<Item = impl Into<Choice<T>>>) -> Self
  where
    Vec<T>: SignalValue,
  {
    Self::of(checked.get(), Some(turning(checked)), choices)
  }

  /// A group whose state the app holds: the checkboxes of `checked` are
  /// checked, and `on_change` is told the whole new set a press asks for: `checked` with the value pressed added,
  /// or taken out. What is drawn is what the app says next.
  pub fn controlled(
    checked: impl IntoIterator<Item = T>,
    choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
    on_change: impl Fn(&[T]) + Send + Sync + 'static,
  ) -> Self {
    Self::of(checked.into_iter().collect(), None, choices).on_change(on_change)
  }

  /// Called on a press, with the whole new set of values checked, after the signal the group is bound to is set.
  /// That the app sets the signal calls nothing. A second handler is called after the first.
  pub fn on_change(mut self, handler: impl Fn(&[T]) + Send + Sync + 'static) -> Self {
    self.on_change.push(Arc::new(handler));
    self
  }

  /// Which way the checkboxes stand: one under the other, unless told. Side by side they go on to the next line
  /// where there is no room.
  pub fn orientation(mut self, orientation: Orientation) -> Self {
    self.orientation = orientation;
    self
  }

  /// What the group is called, to what reads the tree. It draws nothing: a field gives it its own label.
  pub fn label(mut self, label: &str) -> Self {
    self.label = Some(Arc::from(label));
    self
  }

  /// Whether what is checked is not accepted: every box's edge says so.
  pub fn invalid(mut self, invalid: bool) -> Self {
    self.invalid = invalid;
    self
  }

  /// Whether the whole group takes no input.
  pub fn disabled(mut self, disabled: bool) -> Self {
    self.disabled = disabled;
    self
  }

  /// Puts the group in a state the theme's recipe names, or takes it out.
  pub fn state(mut self, state: impl Into<Name>, on: bool) -> Self {
    let state = state.into();
    self.states.retain(|held| *held != state);
    if on {
      self.states.push(state);
    }
    self
  }

  /// Styles one part of this group over what the theme gives it.
  pub fn style(mut self, part: impl Into<Name>, style: impl FnOnce(super::PartStyle) -> super::PartStyle) -> Self {
    self.rules = self.rules.base(part, style);
    self
  }

  /// Lays rules over the theme's recipe for this group: what the component it is in says of it in this place.
  pub fn rules(mut self, rules: &Recipe) -> Self {
    self.rules = self.rules.extend(rules);
    self
  }

  /// Draws the first checkbox that is not disabled as it is under the pointer, held down or focused from the
  /// keyboard, with nothing pointing at it: for a gallery or a test. The other checkboxes are drawn as they are.
  pub fn force(mut self, interaction: Option<Interaction>) -> Self {
    self.forced = interaction;
    self
  }

  /// The id of the group.
  pub fn id(mut self, id: impl Into<Arc<str>>) -> Self {
    self.id = Some(id.into());
    self
  }

  /// What tells the group apart from those beside it.
  pub fn key(mut self, key: impl Into<Arc<str>>) -> Self {
    self.key = Some(key.into());
    self
  }

  /// Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus,
  /// by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does
  /// what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts
  /// on, as a toolbar's over an editor.
  pub fn focusable(mut self, focusable: bool) -> Self {
    self.focusable = focusable;
    self
  }

  /// Builds the group in `theme`. Converting a group into an element does
  /// this in the theme of what is being rendered.
  pub fn build(self, theme: &Theme) -> Element {
    let focusable = self.focusable;
    crate::node::focus_scope::focusable_scope(focusable, move || self.build_focusable(theme))
  }

  fn build_focusable(self, theme: &Theme) -> Element {
    let case = Case {
      variant: None,
      size: None,
      density: None,
      breakpoint: super::current_breakpoint(),
      states: self.states.clone(),
    }
    .state(CheckboxGroupState::Horizontal, !self.orientation.is_vertical())
    .state(CheckboxGroupState::Vertical, self.orientation.is_vertical());
    let recipe = theme
      .resolve::<Self>(&case, Some(&self.rules))
      .owned_by(self.id.as_ref());
    let item = recipe.rules_for(CheckboxGroupPart::Item, CheckboxPart::Root);
    let entry = self
      .choices
      .iter()
      .position(|choice| !self.disabled && !choice.disabled && choice.focusable);
    let checkboxes = self
      .choices
      .iter()
      .enumerate()
      .map(|(index, choice)| {
        let press = toggling(
          choice.value.clone(),
          &self.checked,
          self.bound.clone(),
          self.on_change.clone(),
        );
        let mut checkbox = Checkbox::new(&choice.label)
          .checked(self.checked.contains(&choice.value))
          .invalid(self.invalid)
          .disabled(self.disabled || choice.disabled)
          .focusable(choice.focusable)
          .rules(&item)
          .on_change(move |_| press());
        if Some(index) == entry {
          checkbox = checkbox.force(self.forced);
        }
        checkbox.build(theme)
      })
      .collect();
    let view = CheckboxGroupView {
      label: self.label,
      orientation: self.orientation,
      invalid: self.invalid,
      disabled: self.disabled,
      recipe,
      checkboxes,
      id: self.id,
      key: self.key,
    };
    match theme.renderer::<Self>() {
      Some(renderer) => renderer(view),
      None => view.render(),
    }
  }
}

impl<T: Clone + PartialEq + Send + Sync + 'static> From<CheckboxGroup<T>> for Element {
  fn from(group: CheckboxGroup<T>) -> Self {
    group.build(&current_theme())
  }
}

/// A group of checkboxes as a renderer sees it: what it was given, the style of its parts, and its checkboxes,
/// built with what the group says of each and what a press of each does.
pub struct CheckboxGroupView {
  pub label: Option<Arc<str>>,
  pub orientation: Orientation,
  pub invalid: bool,
  pub disabled: bool,
  /// The style of each part of this group.
  pub recipe: ResolvedRecipe,
  /// Its checkboxes, in order.
  pub checkboxes: Vec<Element>,
  id: Option<Arc<str>>,
  key: Option<Arc<str>>,
}

impl CheckboxGroupView {
  /// The style of a part, as this group is to be drawn.
  pub fn part(&self, part: impl Into<Name>) -> ResolvedPart {
    self.recipe.part(part)
  }

  pub fn theme(&self) -> &Theme {
    self.recipe.theme()
  }

  /// How the default renderer builds a group: its checkboxes one under the other, or side by side and going on to
  /// the next line. It is a group to what reads the tree, called by its label.
  pub fn render(self) -> Element {
    let root = self.part(CheckboxGroupPart::Root);
    let (id, key, label, checkboxes) = (self.id, self.key, self.label, self.checkboxes);
    macro_rules! group {
      ($holder:expr) => {{
        let mut holder = $holder.part(&root).describe("a11y_role", "group");
        if let Some(label) = label {
          holder = holder.describe("a11y_name", label);
        }
        for checkbox in checkboxes {
          holder = holder.child(checkbox);
        }
        if let Some(id) = id {
          holder = holder.id(id);
        }
        if let Some(key) = key {
          holder = holder.key(key);
        }
        holder.into()
      }};
    }
    if self.orientation.is_vertical() {
      group!(Column::new())
    } else {
      group!(Row::new().wrap().align_items(Alignment::Center))
    }
  }
}

impl<T: Clone + PartialEq + Send + Sync + 'static> crate::ui::Styled for CheckboxGroup<T> {
  type Component = Self;

  fn rules(self, rules: &crate::ui::Recipe) -> Self {
    Self::rules(self, rules)
  }

  fn state(self, state: impl Into<crate::ui::Name>, on: bool) -> Self {
    Self::state(self, state, on)
  }
}

impl<T: Send + Sync + 'static> Themed for CheckboxGroup<T> {
  const NAME: &'static str = "checkbox_group";
  type Renderer = CheckboxGroupRenderer;

  fn parts() -> crate::ui::Declared {
    CheckboxGroupPart::declared()
  }

  fn states() -> crate::ui::Declared {
    CheckboxGroupState::declared()
  }

  /// The design's checkboxes (`pencil/lurq-design-system.pen`, Toggles): one
  /// under the other, 12 apart, as its radios are.
  fn recipe() -> Recipe {
    Recipe::new().base(CheckboxGroupPart::Root, |s| s.gap(12.0)).state(
      CheckboxGroupState::Horizontal,
      CheckboxGroupPart::Root,
      |s| s.gap(24.0),
    )
  }
}

impl super::FieldControl for Checkbox {
  /// Called by the field's label where its own is hidden, since the label a person reads is then the field's;
  /// invalid where the field is, and disabled where the field is.
  fn in_field(mut self, field: &super::InField) -> Element {
    if self.label_hidden && !field.label.is_empty() {
      self.label = field.label.clone();
    }
    self.invalid |= field.judgment == Some(super::Judgment::Invalid);
    self.disabled |= field.disabled;
    self.into()
  }
}

impl<T: Clone + PartialEq + Send + Sync + 'static> super::FieldControl for CheckboxGroup<T> {
  /// Called by the field's label unless it has a name of its own, every box invalid where the field is, and
  /// disabled where the field is.
  fn in_field(mut self, field: &super::InField) -> Element {
    if self.label.is_none() && !field.label.is_empty() {
      self.label = Some(field.label.clone());
    }
    self.invalid |= field.judgment == Some(super::Judgment::Invalid);
    self.disabled |= field.disabled;
    self.into()
  }
}
