//! `SwipeRow`: a row a finger swipes aside for its actions.

use std::{
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  time::Duration,
};

use lurq::{
  app::{
    App, Tree,
    component::Component,
    ctx::Ctx,
    events::{MouseButton, TouchPhase},
  },
  components::{Column, Row, SwipeAction, SwipeRow, SwipeRowProps, Text},
  core::Signal,
  node::{Element, color::Color, dimension::Dimension},
};

use crate::support::{pointer_click, run_pass, run_pass_in};

#[derive(Clone)]
struct Setup {
  open: Signal<i8>,
  deleted: Arc<AtomicUsize>,
  flagged: Arc<AtomicUsize>,
}

impl PartialEq for Setup {
  fn eq(&self, other: &Self) -> bool {
    self.open.id() == other.open.id()
  }
}

impl lurq::app::component::DevtoolsInspectable for Setup {
  fn write_info(&self, _buffer: &mut Vec<lurq::app::component::ComponentInfo>) {}
}

struct Page;

impl Component for Page {
  type Props = Setup;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let setup = ctx.props::<Setup>().clone();
    let (deleted, flagged) = (setup.deleted.clone(), setup.flagged.clone());
    let row = SwipeRow::mount(
      ctx,
      SwipeRowProps::new().open(setup.open).trailing([
        SwipeAction::destructive("Delete", move || {
          deleted.fetch_add(1, Ordering::SeqCst);
        }),
        SwipeAction::new("Flag", move || {
          flagged.fetch_add(1, Ordering::SeqCst);
        }),
      ]),
      Row::new()
        .width(Dimension::Pct(100.0))
        .height(60.0)
        .background(Color::from_hex("#ffffff"))
        .child(Text::new("a row")),
    );
    Column::new().width(Dimension::Pct(100.0)).child(row)
  }
}

struct Stage {
  /// The app the tree is of: a pass in it is laid out in its direction.
  app: App,
  tree: Tree,
  open: Signal<i8>,
  deleted: Arc<AtomicUsize>,
  flagged: Arc<AtomicUsize>,
}

fn stage() -> Stage {
  stage_in(lurq::layout::Direction::Ltr)
}

fn stage_in(direction: lurq::layout::Direction) -> Stage {
  let (open, deleted, flagged) = (Signal::new(0), Arc::default(), Arc::default());
  let mut app = App::new();
  app.set_direction(direction);
  let mut tree = Tree::new();
  tree.resize(400, 300);
  tree.mount_root::<Page>(
    &mut app,
    Setup {
      open: open.clone(),
      deleted: Arc::clone(&deleted),
      flagged: Arc::clone(&flagged),
    },
  );
  run_pass_in(&mut tree, &mut app);
  Stage {
    app,
    tree,
    open,
    deleted,
    flagged,
  }
}

/// A finger that lands on the row, goes `by` sideways, rests and lifts: it throws the row nowhere.
fn swipe(tree: &mut Tree, by: f32) {
  swipe_from(tree, &mut App::new(), 300.0, by);
}

/// The same finger, landing `from` across the row of a tree whose passes are `app`'s.
fn swipe_from(tree: &mut Tree, app: &mut App, from: f32, by: f32) {
  tree.touch_event(1, TouchPhase::Start, from, 30.0, None);
  for step in 1..=10 {
    tree.touch_event(1, TouchPhase::Move, from + by * step as f32 / 10.0, 30.0, None);
    run_pass_in(tree, app);
  }
  std::thread::sleep(Duration::from_millis(250));
  tree.touch_event(1, TouchPhase::Move, from + by, 30.0, None);
  tree.touch_event(1, TouchPhase::End, from + by, 30.0, None);
  run_pass_in(tree, app);
  run_pass_in(tree, app);
}

#[test]
fn a_row_swiped_far_enough_stays_open_on_its_actions() {
  let mut stage = stage();
  swipe(&mut stage.tree, -120.0);
  assert_eq!(stage.open.get_untracked(), -1);
  assert_eq!(stage.deleted.load(Ordering::SeqCst), 0, "nothing is done yet");
}

#[test]
fn a_row_swiped_a_little_goes_back() {
  let mut stage = stage();
  swipe(&mut stage.tree, -40.0);
  assert_eq!(stage.open.get_untracked(), 0);
}

#[test]
fn a_row_with_nothing_on_a_side_is_not_swiped_to_it() {
  let mut stage = stage();
  swipe(&mut stage.tree, 90.0);
  assert_eq!(stage.open.get_untracked(), 0);
}

#[test]
fn a_press_on_an_action_does_it_and_closes_the_row() {
  let mut stage = stage();
  stage.open.set(-1);
  for ahead in 1..=3 {
    run_pass(&mut stage.tree);
    stage
      .tree
      .set_animation_clock(Some(std::time::Instant::now() + Duration::from_secs(5 * ahead)));
  }
  run_pass(&mut stage.tree);
  // Two actions of 74 at the trailing edge: the second from the edge is the second given.
  pointer_click(&mut stage.tree, 400.0 - 74.0 - 37.0, 30.0, MouseButton::Left);
  assert_eq!(stage.flagged.load(Ordering::SeqCst), 1);
  assert_eq!(stage.deleted.load(Ordering::SeqCst), 0);
  assert_eq!(stage.open.get_untracked(), 0);
}

#[test]
fn a_swipe_all_the_way_does_the_first_action() {
  let mut stage = stage();
  swipe(&mut stage.tree, -290.0);
  assert_eq!(stage.deleted.load(Ordering::SeqCst), 1);
  assert_eq!(stage.flagged.load(Ordering::SeqCst), 0);
  assert_eq!(stage.open.get_untracked(), 0);
}

/// Whether a text of an action is in the tree.
fn shows(tree: &mut Tree, text: &str) -> bool {
  tree
    .find_element(|element| element.text_content().is_some_and(|content| content == text))
    .is_some()
}

#[test]
fn a_row_at_rest_has_nothing_under_its_content() {
  let mut stage = stage();
  // Under a row at rest an action would show through where an edge of the content falls between two pixels.
  assert!(
    !shows(&mut stage.tree, "Delete"),
    "a closed row has no actions under it"
  );
  stage.open.set(-1);
  run_pass(&mut stage.tree);
  assert!(shows(&mut stage.tree, "Delete"), "an open row shows its actions");
  // Closed again, they stay while the content goes back over them.
  stage.open.set(0);
  run_pass(&mut stage.tree);
  assert!(
    shows(&mut stage.tree, "Delete"),
    "the actions stay while the row closes"
  );
}

#[test]
fn right_to_left_the_trailing_actions_are_at_the_left_and_a_swipe_to_the_right_shows_them() {
  let mut stage = stage_in(lurq::layout::Direction::Rtl);
  swipe_from(&mut stage.tree, &mut stage.app, 100.0, 120.0);
  assert_eq!(
    stage.open.get_untracked(),
    -1,
    "toward the leading edge, which is the right one"
  );
  let mut other = stage_in(lurq::layout::Direction::Rtl);
  swipe_from(&mut other.tree, &mut other.app, 300.0, -90.0);
  assert_eq!(other.open.get_untracked(), 0, "the row has nothing at its leading side");
}
