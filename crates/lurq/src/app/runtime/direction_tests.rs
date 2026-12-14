//! Which way a line runs, carried to every element: the app's direction ([`App::set_direction`]), a subtree's own
//! (`.direction(..)`, [`Ctx::in_direction`]), what a component reads of it where it is built
//! ([`ui::current_direction`](crate::ui::current_direction), [`Ctx::direction`]) and what the layout engine lays
//! each element out in.
//!
//! Nothing is placed by the direction yet, so the layout's side is read where the engine keeps it: the direction a
//! node's layouts are kept for (`LayoutCache::laid_out_in`), which is the one the engine was in when it laid the
//! node out.

use std::cell::{Cell, RefCell};

use crate::{
  app::{App, Tree, component::Component, ctx::Ctx},
  components::{Column, Popup, Rect, Row},
  core::{ElementRef, Signal},
  layout::Direction::{self, Ltr, Rtl},
  node::Element,
};

thread_local! {
  static SIGNALS: RefCell<Vec<Signal<u32>>> = const { RefCell::new(Vec::new()) };
  /// What each render read: who rendered, what the render's surroundings say, what its `Ctx` says.
  static READ: RefCell<Vec<(&'static str, Direction, Direction)>> = const { RefCell::new(Vec::new()) };
  /// A switch a test sets before it mounts: what it means is the component's.
  static SWITCH: Cell<bool> = const { Cell::new(false) };
}

/// A signal the component that creates it renders, for the test to change.
fn revision(ctx: &mut Ctx) -> Signal<u32> {
  let revision = ctx.signal(0);
  SIGNALS.with(|signals| signals.borrow_mut().push(revision.clone()));
  revision
}

/// The `index`th signal [`revision`] made since [`mounted`].
fn bump(index: usize) {
  SIGNALS
    .with(|signals| signals.borrow()[index].clone())
    .update(|value| *value += 1);
}

/// Notes what a render of `who` reads of the direction.
fn read(who: &'static str, ctx: &Ctx) {
  let seen = (who, crate::ui::current_direction(), ctx.direction());
  READ.with(|read| read.borrow_mut().push(seen));
}

/// What the renders of `who` read since it was last asked, in order: each must have read the same of its
/// surroundings and of its `Ctx`.
fn take_read(who: &'static str) -> Vec<Direction> {
  READ.with(|read| {
    let mut read = read.borrow_mut();
    let of_who = read
      .iter()
      .filter(|(name, ..)| *name == who)
      .map(|(_, built_in, ctx)| {
        assert_eq!(built_in, ctx, "{who}: what is built and the `Ctx` say the same");
        *built_in
      })
      .collect();
    read.retain(|(name, ..)| *name != who);
    of_who
  })
}

fn mounted<C: Component<Props = ()>>(app: App) -> (Tree, App) {
  SIGNALS.with(|signals| signals.borrow_mut().clear());
  READ.with(|read| read.borrow_mut().clear());
  let mut app = app;
  let mut tree = Tree::new();
  tree.resize(400, 300);
  tree.mount_root::<C>(&mut app, ());
  settle(&mut tree, &mut app);
  (tree, app)
}

/// Passes until one lays out nothing: how many nodes were laid out from scratch on the way.
fn settle(tree: &mut Tree, app: &mut App) -> usize {
  let mut laid_out = 0;
  for _ in 0..8 {
    crate::core::layout_dirty::LAYOUTS.with(|layouts| layouts.set(0));
    let report = tree.pass_headless(app);
    let layouts = crate::core::layout_dirty::LAYOUTS.with(|layouts| layouts.get());
    if !report.layout_updated && layouts == 0 {
      return laid_out;
    }
    laid_out += layouts;
  }
  panic!("the tree did not settle");
}

/// The direction the element with `id` was last laid out in.
fn laid_out_in(tree: &Tree, id: &str) -> Direction {
  let root = tree.root.as_ref().expect("the tree has a root");
  let node = super::find_by_element_id(root, id).unwrap_or_else(|| panic!("#{id} is in the tree"));
  assert!(node.layout_cache.has_cached_result(), "#{id} is laid out");
  node.layout_cache.laid_out_in()
}

/// A column of a row of two boxes, and a box under it.
struct Plain;

impl Component for Plain {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    read("plain", ctx);
    Column::new()
      .id("root")
      .child(
        Row::new()
          .id("row")
          .child(Rect::new(10.0, 10.0).id("first"))
          .child(Rect::new(10.0, 10.0).id("second")),
      )
      .child(Rect::new(10.0, 10.0).id("under"))
  }
}

#[test]
fn an_app_is_left_to_right_until_it_says_otherwise() {
  let (tree, app) = mounted::<Plain>(App::new());
  assert_eq!(app.direction(), Ltr);
  assert_eq!(take_read("plain"), [Ltr]);
  for id in ["root", "row", "first", "second", "under"] {
    assert_eq!(laid_out_in(&tree, id), Ltr, "#{id}");
  }
}

#[test]
fn the_apps_direction_is_every_elements_and_a_change_of_it_lays_the_tree_out_again() {
  let (mut tree, mut app) = mounted::<Plain>(App::new());
  take_read("plain");

  app.set_direction(Rtl);
  assert!(settle(&mut tree, &mut app) >= 5, "every element is laid out again");
  assert_eq!(take_read("plain"), [Rtl], "what read it is rendered again, once");
  for id in ["root", "row", "first", "second", "under"] {
    assert_eq!(laid_out_in(&tree, id), Rtl, "#{id}");
  }

  // The same direction told again is no change: nothing is rendered or laid out.
  app.set_direction(Rtl);
  assert_eq!(settle(&mut tree, &mut app), 0);
  assert_eq!(take_read("plain"), []);

  app.set_direction(Ltr);
  assert!(settle(&mut tree, &mut app) >= 5);
  assert_eq!(laid_out_in(&tree, "second"), Ltr);
}

#[test]
fn an_app_that_starts_right_to_left_is_laid_out_so_at_once() {
  let app = App::new();
  app.set_direction(Rtl);
  let (tree, _app) = mounted::<Plain>(app);
  assert_eq!(take_read("plain"), [Rtl]);
  assert_eq!(laid_out_in(&tree, "root"), Rtl);
  assert_eq!(laid_out_in(&tree, "first"), Rtl);
}

/// A panel that says its own direction, with one in it that says the other, and a box beside them.
struct Nested;

impl Component for Nested {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new()
      .id("root")
      .child(
        Row::new()
          .id("held")
          .direction(Ltr)
          .child(Rect::new(10.0, 10.0).id("inside"))
          .child(
            Row::new()
              .id("back")
              .direction(Rtl)
              .child(Rect::new(10.0, 10.0).id("deep")),
          ),
      )
      .child(Rect::new(10.0, 10.0).id("beside"))
  }
}

#[test]
fn a_subtree_that_says_a_direction_is_laid_out_in_it_whatever_the_apps_is() {
  let app = App::new();
  app.set_direction(Rtl);
  let (mut tree, mut app) = mounted::<Nested>(app);
  let expect = |tree: &Tree, around: Direction| {
    assert_eq!(laid_out_in(tree, "root"), around);
    assert_eq!(laid_out_in(tree, "beside"), around);
    assert_eq!(
      laid_out_in(tree, "held"),
      Ltr,
      "an element is laid out in the direction it says"
    );
    assert_eq!(laid_out_in(tree, "inside"), Ltr, "and so is what is in it");
    assert_eq!(
      laid_out_in(tree, "back"),
      Rtl,
      "the nearest element that says one is heard"
    );
    assert_eq!(laid_out_in(tree, "deep"), Rtl);
  };
  expect(&tree, Rtl);

  app.set_direction(Ltr);
  settle(&mut tree, &mut app);
  expect(&tree, Ltr);
}

/// A panel whose direction a signal turns, around boxes that do not change; with the switch on, the panel says no
/// direction at all.
struct Turned {
  turns: Signal<u32>,
}

impl Component for Turned {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Self { turns: revision(ctx) }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    let turns = self.turns.get();
    let panel = Row::new()
      .id("panel")
      .child(Rect::new(10.0, 10.0).id("inside"))
      .child(Column::new().id("group").child(Rect::new(10.0, 10.0).id("deep")));
    let panel = match (SWITCH.get(), turns % 2) {
      (true, _) => panel,
      (false, 0) => panel.direction(Ltr),
      (false, _) => panel.direction(Rtl),
    };
    Column::new()
      .id("root")
      .child(panel)
      .child(Rect::new(10.0, 10.0).id("beside"))
  }
}

#[test]
fn an_element_given_another_direction_lays_out_again_what_is_in_it() {
  SWITCH.set(false);
  let (mut tree, mut app) = mounted::<Turned>(App::new());
  for id in ["panel", "inside", "group", "deep"] {
    assert_eq!(laid_out_in(&tree, id), Ltr, "#{id}");
  }

  // The boxes in the panel are the ones they were: only the direction above them is another one.
  bump(0);
  assert!(
    settle(&mut tree, &mut app) >= 4,
    "the panel and what is in it are laid out again"
  );
  for id in ["panel", "inside", "group", "deep"] {
    assert_eq!(laid_out_in(&tree, id), Rtl, "#{id}");
  }
  assert_eq!(
    laid_out_in(&tree, "beside"),
    Ltr,
    "what is beside the panel is in the app's"
  );
  assert_eq!(laid_out_in(&tree, "root"), Ltr);

  bump(0);
  settle(&mut tree, &mut app);
  assert_eq!(laid_out_in(&tree, "deep"), Ltr);
}

#[test]
fn a_direction_that_stays_costs_a_render_no_more_layouts_than_none() {
  let laid_out_by_a_render = |directed: bool| {
    SWITCH.set(!directed);
    let (mut tree, mut app) = mounted::<Turned>(App::new());
    // Two turns: the panel says the direction it said, where it says one.
    bump(0);
    bump(0);
    let laid_out = settle(&mut tree, &mut app);
    SWITCH.set(false);
    laid_out
  };
  assert_eq!(laid_out_by_a_render(true), laid_out_by_a_render(false));
}

/// A component with a box and a component in it: the test renders it again by its own signal.
struct Panel {
  renders: Signal<u32>,
}

impl Component for Panel {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Self { renders: revision(ctx) }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let _ = self.renders.get();
    read("panel", ctx);
    let column = Column::new()
      .id("panel")
      .child(Rect::new(10.0, 10.0).id("inside"))
      .child(ctx.mount::<Leaf>(()));
    // With the switch on the panel holds itself left to right, as a player does.
    if SWITCH.get() { column.direction(Ltr) } else { column }
  }
}

struct Leaf;

impl Component for Leaf {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    read("leaf", ctx);
    Rect::new(10.0, 10.0).id("leaf")
  }
}

/// Mounts the panel in a right-to-left subtree while its signal is even, and plainly while it is odd.
struct Host {
  renders: Signal<u32>,
}

impl Component for Host {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Self { renders: revision(ctx) }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    read("host", ctx);
    let panel = if self.renders.get() % 2 == 0 {
      ctx.in_direction(Rtl, |ctx| ctx.mount::<Panel>(()))
    } else {
      ctx.mount::<Panel>(())
    };
    Column::new()
      .id("root")
      .child(panel)
      .child(Rect::new(10.0, 10.0).id("beside"))
  }
}

/// The host's signal, and the panel's: in the order they are made.
const HOST: usize = 0;
const PANEL: usize = 1;

#[test]
fn a_component_mounted_in_a_direction_is_built_and_laid_out_in_it() {
  SWITCH.set(false);
  let (mut tree, mut app) = mounted::<Host>(App::new());
  assert_eq!(take_read("host"), [Ltr], "what mounts it is in the app's");
  assert_eq!(take_read("panel"), [Rtl]);
  assert_eq!(take_read("leaf"), [Rtl], "and so is a component it mounts");
  let expect = |tree: &Tree, when: &str| {
    for id in ["panel", "inside", "leaf"] {
      assert_eq!(laid_out_in(tree, id), Rtl, "#{id}, {when}");
    }
    assert_eq!(laid_out_in(tree, "beside"), Ltr, "#beside, {when}");
    assert_eq!(laid_out_in(tree, "root"), Ltr, "#root, {when}");
  };
  expect(&tree, "at first");

  // The panel renders again by itself: its fresh root is the subtree's root as the one it replaces was.
  bump(PANEL);
  settle(&mut tree, &mut app);
  assert_eq!(take_read("panel"), [Rtl]);
  expect(&tree, "after the component rendered again by itself");

  // The app's direction is not the panel's: it is rendered again for nothing, and stays as it is.
  app.set_direction(Rtl);
  settle(&mut tree, &mut app);
  assert_eq!(take_read("host"), [Rtl]);
  app.set_direction(Ltr);
  settle(&mut tree, &mut app);
  assert_eq!(take_read("host"), [Ltr]);
  assert!(take_read("panel").iter().all(|read| *read == Rtl));
  expect(&tree, "after the app's direction went and came back");
}

#[test]
fn a_component_no_longer_mounted_in_a_direction_is_in_the_one_around_it_again() {
  SWITCH.set(false);
  let (mut tree, mut app) = mounted::<Host>(App::new());
  take_read("panel");
  take_read("leaf");

  bump(HOST);
  settle(&mut tree, &mut app);
  assert_eq!(
    take_read("panel"),
    [Ltr],
    "it is rendered again, in the app's direction"
  );
  assert_eq!(take_read("leaf"), [Ltr]);
  for id in ["panel", "inside", "leaf", "beside"] {
    assert_eq!(laid_out_in(&tree, id), Ltr, "#{id}");
  }

  // By itself now, it stays there.
  bump(PANEL);
  settle(&mut tree, &mut app);
  assert_eq!(laid_out_in(&tree, "panel"), Ltr);

  bump(HOST);
  settle(&mut tree, &mut app);
  assert_eq!(take_read("panel").last(), Some(&Rtl));
  for id in ["panel", "inside", "leaf"] {
    assert_eq!(laid_out_in(&tree, id), Rtl, "#{id}, mounted in the direction again");
  }
}

#[test]
fn a_root_that_says_its_own_direction_keeps_it_in_any_it_is_mounted_in() {
  SWITCH.set(true);
  let (mut tree, mut app) = mounted::<Host>(App::new());
  SWITCH.set(false);
  // What the panel builds is told the direction it is mounted in; what it lays out is held by its root.
  let expect = |tree: &Tree, when: &str| {
    for id in ["panel", "inside", "leaf"] {
      assert_eq!(laid_out_in(tree, id), Ltr, "#{id}, {when}");
    }
  };
  expect(&tree, "mounted right to left");

  SWITCH.set(true);
  bump(PANEL);
  settle(&mut tree, &mut app);
  expect(&tree, "after it rendered again by itself");

  // In an app that runs right to left, and mounted in no direction: the root still says its own.
  app.set_direction(Rtl);
  bump(HOST);
  settle(&mut tree, &mut app);
  expect(&tree, "mounted in no direction, in a right-to-left app");
  assert_eq!(laid_out_in(&tree, "beside"), Rtl);
  SWITCH.set(false);
}

/// A box in a left-to-right panel of a right-to-left app that shows a layer, and one outside the panel that
/// shows another.
struct Layered {
  anchors: [ElementRef; 2],
}

impl Component for Layered {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self {
      anchors: [ElementRef::new(), ElementRef::new()],
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let [held, plain] = self.anchors.clone();
    let held = ctx.in_direction(Ltr, |_| {
      Row::new()
        .id("held")
        .child(Rect::new(10.0, 10.0).id("anchor").ref_element(held.clone()))
        .child(Popup::new(held, Rect::new(20.0, 20.0).id("layer")).open_when(true))
    });
    Column::new()
      .id("root")
      .child(held)
      .child(Rect::new(10.0, 10.0).id("other").ref_element(plain.clone()))
      .child(Popup::new(plain, Rect::new(20.0, 20.0).id("plain-layer")).open_when(true))
  }
}

#[test]
fn a_layer_is_laid_out_in_the_direction_of_where_it_is_declared() {
  let app = App::new();
  app.set_direction(Rtl);
  let (tree, _app) = mounted::<Layered>(app);
  assert_eq!(laid_out_in(&tree, "anchor"), Ltr);
  assert_eq!(
    laid_out_in(&tree, "layer"),
    Ltr,
    "over the tree, and still of its subtree"
  );
  assert_eq!(
    laid_out_in(&tree, "plain-layer"),
    Rtl,
    "a layer declared in none is in the app's"
  );
}
