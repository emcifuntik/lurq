//! An open overlay is copied out of the tree once in a pass that lays out: its layer is built of that copy.

use std::cell::RefCell;

use super::Tree;
use crate::{
  app::{
    App,
    component::Component,
    ctx::{Ctx, OVERLAY_COPIES, Placement},
  },
  components::{Column, Overlay, Rect, Text},
  core::{ElementRef, Signal},
  node::Element,
};

thread_local! {
  static BESIDE: RefCell<Option<Signal<f32>>> = const { RefCell::new(None) };
}

/// Renders again on its own signal, beside the overlay.
struct Beside {
  width: Signal<f32>,
}

impl Component for Beside {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    let width = ctx.signal(10.0);
    BESIDE.with_borrow_mut(|beside| *beside = Some(width.clone()));
    Self { width }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Rect::new(self.width.get(), 20.0)
  }
}

struct Page {
  anchor: ElementRef,
}

impl Component for Page {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      anchor: ctx.element_ref(),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let beside = ctx.mount::<Beside>(());
    let menu = Overlay::new(
      Column::new()
        .id("menu")
        .child(Text::new("Copy"))
        .child(Text::new("Paste")),
    )
    .anchor(self.anchor.clone())
    .placement(Placement::BottomStart);
    Column::new()
      .child(Rect::new(80.0, 20.0).ref_element(self.anchor.clone()))
      .child(beside)
      .child(menu)
  }
}

#[test]
fn an_open_overlay_is_copied_once_in_a_pass() {
  let (mut app, mut tree) = (App::new(), Tree::new());
  tree.resize(400, 300);
  tree.mount_root::<Page>(&mut app, ());
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  let menu = |tree: &mut Tree| {
    tree
      .get_element_by_id_mut("menu")
      .and_then(|menu| menu.bounds())
      .expect("the menu is open")
  };
  let before = menu(&mut tree);

  OVERLAY_COPIES.set(0);
  BESIDE.with_borrow(|beside| beside.as_ref().expect("mounted").set(30.0));
  let report = tree.pass_headless(&mut app);
  assert!(report.layout_recalculated, "the page is laid out");
  assert_eq!(OVERLAY_COPIES.get(), 1);
  let after = menu(&mut tree);
  assert_eq!((after.x, after.y, after.width), (before.x, before.y, before.width));
}
