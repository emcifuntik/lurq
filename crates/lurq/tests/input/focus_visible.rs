//! Focus-visible: a focus ring for keyboard focus only, like CSS `:focus-visible`, and for a focus that is shown
//! whatever the last input was: one an app asks for so (`Ctx::focus_visible`, `ElementHandle::focus_visible`) and
//! the one a layer that takes the focus puts on a control as it opens.

use std::sync::Arc;

#[allow(deprecated)]
use lurq::{
  app::{
    App, Tree,
    component::Component,
    ctx::Ctx,
    events::{MouseButton, TouchPhase},
    theme::BorderSize,
  },
  components::{Button, Checkbox, Column, Modal, Popup, Rect, Root, Slider, TextInput},
  core::{ElementRef, Signal},
  node::{CheckboxStyle, Element, SliderPartStyle, Style, color::Color, interaction_state::InteractionState},
};

use crate::support::{RenderSnapshot, pointer_click, render_pass};

const FOCUSED: &str = "#16a34a";
const RING: &str = "#2563eb";

fn has_fill(snapshot: &RenderSnapshot, hex: &str) -> bool {
  snapshot.rects.iter().any(|rect| rect.color == Color::from_hex(hex))
}

fn has_stroke(snapshot: &RenderSnapshot, hex: &str) -> bool {
  snapshot
    .rects
    .iter()
    .any(|rect| rect.stroke_color == Color::from_hex(hex) && rect.stroke.iter().any(|width| *width > 0.0))
}

fn key(tree: &mut Tree, key: &str, ctrl: bool) {
  tree.key_down(key.to_owned(), key.to_owned(), false, ctrl, false);
  tree.key_up(key.to_owned(), key.to_owned(), false, ctrl, false);
}

fn tab(tree: &mut Tree) {
  key(tree, "Tab", false);
}

fn click_center(tree: &mut Tree, id: &str) {
  let (x, y) = tree
    .get_element_by_id_mut(id)
    .and_then(|element| element.bounds())
    .expect("element should be laid out")
    .center();
  pointer_click(tree, x, y, MouseButton::Left);
}

fn focused_id(tree: &Tree) -> Option<String> {
  tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned))
}

struct Screen {
  tree: Tree,
  state: InteractionState,
  save: ElementRef,
}

/// Two buttons: `save` fills green on any focus and draws a blue ring only on
/// keyboard focus.
fn screen() -> Screen {
  let state = InteractionState::new();
  let save = ElementRef::new();
  let mut tree = Tree::new();
  tree.set_root(
    Column::new()
      .child(
        Button::new("Save")
          .id("save")
          .size(120.0, 32.0)
          .tab_index(0)
          .background("#e5e7eb")
          .interactive(state.clone())
          .ref_element(save.clone())
          .focused_style(Style::new().background(FOCUSED))
          .focus_visible(|style| style.border_inside(BorderSize::Sm, RING)),
      )
      .child(Button::new("Open").id("open").size(120.0, 32.0).tab_index(0)),
  );
  render_pass(&mut tree);
  Screen { tree, state, save }
}

#[test]
fn tab_shows_the_focus_visible_style() {
  let mut screen = screen();
  assert!(!has_stroke(&render_pass(&mut screen.tree), RING));

  tab(&mut screen.tree);
  let frame = render_pass(&mut screen.tree);
  assert!(has_stroke(&frame, RING), "keyboard focus draws the ring");
  assert!(has_fill(&frame, FOCUSED), "focused_style still applies");
  assert!(screen.tree.focus_visible());
  assert!(screen.state.is_focus_visible());
  assert!(screen.save.focused() && screen.save.focus_visible());
}

#[test]
fn click_focuses_without_the_focus_visible_style() {
  let mut screen = screen();
  click_center(&mut screen.tree, "save");
  let frame = render_pass(&mut screen.tree);

  assert_eq!(focused_id(&screen.tree).as_deref(), Some("save"));
  assert!(has_fill(&frame, FOCUSED), "focused_style shows on any focus");
  assert!(!has_stroke(&frame, RING), "a click draws no ring");
  assert!(!screen.tree.focus_visible());
  assert!(screen.state.is_focused() && !screen.state.is_focus_visible());
  assert!(!screen.save.focus_visible());
}

#[test]
fn a_key_press_after_a_click_shows_the_ring() {
  let mut screen = screen();
  click_center(&mut screen.tree, "save");
  render_pass(&mut screen.tree);

  key(&mut screen.tree, "Shift", false);
  key(&mut screen.tree, "c", true);
  assert!(
    !screen.tree.focus_visible(),
    "bare modifiers and shortcuts keep the pointer modality"
  );

  key(&mut screen.tree, "ArrowDown", false);
  assert!(screen.tree.focus_visible());
  assert!(has_stroke(&render_pass(&mut screen.tree), RING));
}

#[test]
fn a_pointer_press_after_keyboard_focus_hides_the_ring() {
  let mut screen = screen();
  tab(&mut screen.tree);
  assert!(screen.tree.focus_visible());

  click_center(&mut screen.tree, "save");
  let frame = render_pass(&mut screen.tree);
  assert_eq!(focused_id(&screen.tree).as_deref(), Some("save"));
  assert!(!screen.tree.focus_visible());
  assert!(!has_stroke(&frame, RING));
  assert!(has_fill(&frame, FOCUSED));
}

#[test]
fn the_focus_visible_signal_follows_the_modality() {
  let screen = screen();
  let mut tree = screen.tree;
  let visible = screen.save.focus_visible_signal();
  assert!(!visible.get());

  tab(&mut tree);
  assert!(visible.get());
  click_center(&mut tree, "save");
  assert!(!visible.get());
  key(&mut tree, "a", false);
  assert!(visible.get());
  tab(&mut tree);
  assert_eq!(focused_id(&tree).as_deref(), Some("open"));
  assert!(!visible.get(), "losing focus loses focus-visible");
}

#[test]
fn a_focus_request_inherits_the_last_input_modality() {
  let mut screen = screen();
  screen.tree.get_element_by_id_mut("save").expect("save").focus();
  assert!(!screen.tree.focus_visible(), "before any input the modality is pointer");

  tab(&mut screen.tree);
  screen.tree.get_element_by_id_mut("save").expect("save").focus();
  assert_eq!(focused_id(&screen.tree).as_deref(), Some("save"));
  assert!(
    screen.tree.focus_visible(),
    "after keyboard input a request shows the ring"
  );

  click_center(&mut screen.tree, "open");
  screen.tree.get_element_by_id_mut("save").expect("save").focus();
  assert!(!screen.tree.focus_visible(), "after a click a request shows no ring");
}

#[test]
fn a_clicked_text_input_is_focus_visible() {
  let state = InteractionState::new();
  let mut tree = Tree::new();
  tree.set_root(
    Column::new().child(
      TextInput::new(Signal::new(String::new()))
        .id("name")
        .size(200.0, 32.0)
        .interactive(state.clone())
        .focus_visible(|style| style.border_inside(BorderSize::Sm, RING)),
    ),
  );
  render_pass(&mut tree);

  click_center(&mut tree, "name");
  assert_eq!(focused_id(&tree).as_deref(), Some("name"));
  assert!(tree.focus_visible());
  assert!(state.is_focus_visible());
  assert!(has_stroke(&render_pass(&mut tree), RING));
}

#[test]
#[allow(deprecated)]
fn checkbox_box_focused_style_is_keyboard_only() {
  let mut tree = Tree::new();
  tree.set_root(
    Column::new().child(
      Checkbox::new(Signal::new(false))
        .id("check")
        .size(16.0, 16.0)
        .tab_index(0)
        .box_style(CheckboxStyle::new().size(16.0, 16.0))
        .box_focused_style(CheckboxStyle::new().border_inside(BorderSize::Sm, RING)),
    ),
  );
  render_pass(&mut tree);

  click_center(&mut tree, "check");
  assert_eq!(focused_id(&tree).as_deref(), Some("check"));
  assert!(!has_stroke(&render_pass(&mut tree), RING), "a click draws no ring");

  key(&mut tree, "ArrowDown", false);
  assert!(has_stroke(&render_pass(&mut tree), RING));
}

#[test]
fn slider_thumb_focused_style_is_keyboard_only() {
  let mut tree = Tree::new();
  tree.set_root(
    Column::new().child(
      Slider::new(Signal::new(5))
        .id("volume")
        .range(0, 10)
        .size(200.0, 24.0)
        .tab_index(0)
        .thumb_style(SliderPartStyle::new().size(16.0, 16.0).background("#111827"))
        .thumb_focused_style(SliderPartStyle::new().border_inside(BorderSize::Sm, RING)),
    ),
  );
  render_pass(&mut tree);

  click_center(&mut tree, "volume");
  assert_eq!(focused_id(&tree).as_deref(), Some("volume"));
  assert!(!has_stroke(&render_pass(&mut tree), RING), "a click draws no ring");

  tab(&mut tree);
  assert!(has_stroke(&render_pass(&mut tree), RING));
}

#[test]
fn a_focus_asked_to_be_shown_draws_its_ring_after_a_click() {
  let mut screen = screen();
  click_center(&mut screen.tree, "open");
  screen.tree.get_element_by_id_mut("save").expect("save").focus_visible();
  assert_eq!(focused_id(&screen.tree).as_deref(), Some("save"));
  assert!(screen.tree.focus_visible(), "asked to be shown");
  assert!(screen.save.focus_visible() && screen.state.is_focus_visible());
  assert!(has_stroke(&render_pass(&mut screen.tree), RING), "its ring is drawn");

  // A plain request for the focus it has leaves it shown.
  screen.tree.get_element_by_id_mut("save").expect("save").focus();
  assert!(screen.tree.focus_visible());

  // A press of the pointer takes the ring away, on the control itself too.
  click_center(&mut screen.tree, "save");
  assert_eq!(focused_id(&screen.tree).as_deref(), Some("save"));
  assert!(!screen.tree.focus_visible(), "a press shows no ring");
  assert!(!has_stroke(&render_pass(&mut screen.tree), RING));
}

#[test]
fn a_focus_that_is_shown_is_that_focus_alone() {
  let mut screen = screen();
  click_center(&mut screen.tree, "open");
  screen.tree.get_element_by_id_mut("save").expect("save").focus_visible();
  screen.tree.get_element_by_id_mut("open").expect("open").focus();
  assert_eq!(focused_id(&screen.tree).as_deref(), Some("open"));
  assert!(
    !screen.tree.focus_visible(),
    "the focus that goes elsewhere follows the last input"
  );
  assert!(!screen.save.focus_visible());

  // What has the focus already and is asked to be shown is shown.
  screen.tree.get_element_by_id_mut("open").expect("open").focus_visible();
  assert!(screen.tree.focus_visible());
}

#[test]
fn a_focus_asked_to_be_shown_is_shown_after_a_finger_too() {
  let mut screen = screen();
  screen.tree.finger(1, TouchPhase::Start, 300.0, 300.0, None);
  screen.tree.finger(1, TouchPhase::End, 300.0, 300.0, None);
  screen.tree.get_element_by_id_mut("save").expect("save").focus_visible();
  assert!(screen.tree.focus_visible(), "the app asked for it");
  // The finger that lands next takes it away.
  screen.tree.finger(1, TouchPhase::Start, 300.0, 300.0, None);
  screen.tree.finger(1, TouchPhase::End, 300.0, 300.0, None);
  assert!(!screen.tree.focus_visible());
}

#[derive(Clone, Copy, PartialEq, lurq::DevtoolsInspectable)]
enum Ask {
  Nothing,
  Focus,
  FocusVisible,
}

struct AskState {
  target: ElementRef,
  ask: Signal<Ask>,
}

#[derive(Clone, lurq::DevtoolsInspectable)]
struct AskProps(#[devtools_ignore] Arc<AskState>);

impl PartialEq for AskProps {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

/// Two buttons; render asks for the focus of the first as the signal says, and the second asks for it shown
/// from its handler, through a `FocusHandle`.
struct Asking;

impl Component for Asking {
  type Props = AskProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let state = ctx.props::<Self::Props>().0.clone();
    match state.ask.get() {
      Ask::Nothing => {}
      Ask::Focus => ctx.focus(&state.target),
      Ask::FocusVisible => ctx.focus_visible(&state.target),
    }
    let (handle, target) = (ctx.focus_handle(), state.target.clone());
    Column::new()
      .child(
        Button::new("Save")
          .id("save")
          .size(120.0, 32.0)
          .tab_index(0)
          .ref_element(state.target.clone()),
      )
      .child(
        Button::new("Go")
          .id("go")
          .size(120.0, 32.0)
          .tab_index(0)
          .on_click(move |_| handle.focus_visible(&target)),
      )
      .child(Button::new("Other").id("other").size(120.0, 32.0).tab_index(0))
  }
}

fn asking() -> (Tree, App, Arc<AskState>) {
  let state = Arc::new(AskState {
    target: ElementRef::new(),
    ask: Signal::new(Ask::Nothing),
  });
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.mount_root::<Asking>(&mut app, AskProps(state.clone()));
  tree.pass_headless(&mut app);
  (tree, app, state)
}

#[test]
fn ctx_focus_visible_shows_the_ring_after_a_click_and_ctx_focus_does_not() {
  let (mut tree, mut app, state) = asking();
  click_center(&mut tree, "other");
  state.ask.set(Ask::Focus);
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  assert!(state.target.focused());
  assert!(!tree.focus_visible(), "`Ctx::focus` follows the last input, a click");

  let (mut tree, mut app, state) = asking();
  click_center(&mut tree, "other");
  state.ask.set(Ask::FocusVisible);
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  assert!(state.target.focused());
  assert!(tree.focus_visible(), "`Ctx::focus_visible` shows it");
  assert!(state.target.focus_visible());
}

#[test]
fn a_focus_handle_asks_for_a_focus_that_is_shown() {
  let (mut tree, mut app, state) = asking();
  click_center(&mut tree, "go");
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  assert_eq!(focused_id(&tree).as_deref(), Some("save"));
  assert!(tree.focus_visible(), "asked from a handler of a click");
  assert!(state.target.focus_visible());
}

/// A page with a button and, where `open`, a modal that takes the focus with two buttons in it.
fn page_with_modal(open: bool) -> Column {
  Column::new()
    .size(400.0, 300.0)
    .child(Button::new("Open").id("open").size(120.0, 32.0).tab_index(0))
    .child(
      Modal::new(
        Column::new()
          .child(Button::new("Cancel").id("cancel").size(120.0, 32.0).tab_index(0))
          .child(Button::new("Confirm").id("confirm").size(120.0, 32.0).tab_index(0)),
      )
      .open_when(open)
      .target(Root)
      .takes_focus(true),
    )
}

/// The same with an overlay that takes the focus, hung from a box of the page.
fn page_with_overlay(open: bool) -> Column {
  let anchor = ElementRef::new();
  Column::new()
    .size(400.0, 300.0)
    .child(Button::new("Open").id("open").size(120.0, 32.0).tab_index(0))
    .child(Rect::new(80.0, 24.0).ref_element(anchor.clone()))
    .child(
      Popup::new(
        anchor,
        Column::new()
          .child(Button::new("Cancel").id("cancel").size(120.0, 32.0).tab_index(0))
          .child(Button::new("Confirm").id("confirm").size(120.0, 32.0).tab_index(0)),
      )
      .open_when(open)
      .takes_focus(true),
    )
}

/// The page with its layer closed, the `input` that comes before the layer opens, and the page with it open.
fn opened_after(page: fn(bool) -> Column, input: impl FnOnce(&mut Tree)) -> Tree {
  let mut tree = Tree::new();
  tree.set_root(page(false));
  tree.pass_headless(&mut App::new());
  input(&mut tree);
  tree.set_root(page(true));
  tree.pass_headless(&mut App::new());
  tree.pass_headless(&mut App::new());
  assert_eq!(focused_id(&tree).as_deref(), Some("cancel"), "the layer took the focus");
  tree
}

#[test]
fn a_layer_that_takes_the_focus_shows_it_after_a_press_of_the_mouse() {
  for page in [page_with_modal as fn(bool) -> Column, page_with_overlay] {
    let tree = opened_after(page, |tree| click_center(tree, "open"));
    assert!(tree.focus_visible(), "opened by the mouse");

    let tree = opened_after(page, |tree| key(tree, "Enter", false));
    assert!(tree.focus_visible(), "opened by a key");

    let tree = opened_after(page, |_| {});
    assert!(tree.focus_visible(), "opened before any input");
  }
}

#[test]
fn a_layer_opened_by_a_finger_shows_no_ring_until_a_key_is_pressed() {
  for page in [page_with_modal as fn(bool) -> Column, page_with_overlay] {
    let mut tree = opened_after(page, |tree| {
      tree.finger(1, TouchPhase::Start, 60.0, 16.0, None);
      tree.finger(1, TouchPhase::End, 60.0, 16.0, None);
    });
    assert!(!tree.focus_visible(), "opened by a finger");
    key(&mut tree, "ArrowDown", false);
    assert!(tree.focus_visible(), "a key shows it");
  }
}

#[test]
fn a_press_of_the_mouse_takes_away_the_ring_a_layer_showed() {
  let mut tree = opened_after(page_with_modal, |tree| click_center(tree, "open"));
  assert!(tree.focus_visible());
  // Beside the buttons: the focus stays on the one that had it.
  pointer_click(&mut tree, 300.0, 250.0, MouseButton::Left);
  assert!(!tree.focus_visible(), "a press shows no ring");
}
