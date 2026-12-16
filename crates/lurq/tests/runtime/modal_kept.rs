//! Issue #386: an open modal whose declaration did not change is the layer it was. A component beside it that
//! renders again leaves it as it is; a change of what it holds, of its owner's render, of where it stands or of
//! the window shows in it at once.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx},
  components::{Column, Modal, Rect, Root, Stack, Text},
  core::Signal,
  layout::quad::QuadContent,
  node::{Element, dimension::Dimension},
};

/// The signals a test sets: one read beside the modal, one in it, and one the page reads around it.
#[derive(Default)]
struct Signals {
  beside: Mutex<Option<Signal<u32>>>,
  inside: Mutex<Option<Signal<u32>>>,
  page: Mutex<Option<Signal<u32>>>,
}

#[derive(Clone)]
struct Shared(Arc<Signals>);

#[cfg(feature = "devtools")]
impl lurq::app::component::DevtoolsInspectable for Shared {
  fn write_info(&self, _buffer: &mut Vec<lurq::app::component::ComponentInfo>) {}
}

impl PartialEq for Shared {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

/// Renders again on its own signal, beside the modal.
struct Beside {
  tick: Signal<u32>,
}

impl Component for Beside {
  type Props = Shared;

  fn create(ctx: &mut Ctx) -> Self {
    let tick = ctx.signal(0);
    *ctx.props::<Shared>().0.beside.lock().unwrap() = Some(tick.clone());
    Self { tick }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Rect::new(100.0 + self.tick.get() as f32, 20.0)
  }
}

/// What the modal holds: a list of rows, and a count it renders again on.
struct Inside {
  count: Signal<u32>,
}

impl Component for Inside {
  type Props = Shared;

  fn create(ctx: &mut Ctx) -> Self {
    let count = ctx.signal(0);
    *ctx.props::<Shared>().0.inside.lock().unwrap() = Some(count.clone());
    Self { count }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    (0..200).fold(
      Column::new()
        .id("inside")
        .width(Dimension::Pct(100.0))
        .child(Text::new(&format!("count {}", self.count.get()))),
      |column, row| column.child(Text::new(&format!("row {row}"))),
    )
  }
}

struct Page {
  title: Signal<u32>,
}

impl Component for Page {
  type Props = Shared;

  fn create(ctx: &mut Ctx) -> Self {
    let title = ctx.signal(0);
    *ctx.props::<Shared>().0.page.lock().unwrap() = Some(title.clone());
    Self { title }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let shared = ctx.props::<Shared>().clone();
    let beside = ctx.mount::<Beside>(shared.clone());
    let inside = ctx.mount::<Inside>(shared);
    let content = Column::new()
      .width(Dimension::Pct(100.0))
      .child(Text::new(&format!("title {}", self.title.get())))
      .child(inside);
    Stack::new()
      .child(beside)
      .child(Modal::new(content).target(Root).open_when(true))
  }
}

struct Stage {
  app: App,
  tree: Tree,
  signals: Arc<Signals>,
}

impl Stage {
  fn new() -> Self {
    let signals = Arc::new(Signals::default());
    let mut app = App::new();
    let mut tree = Tree::new();
    tree.resize(800, 600);
    tree.mount_root::<Page>(&mut app, Shared(signals.clone()));
    tree.pass_headless(&mut app);
    Self { app, tree, signals }
  }

  fn set(&mut self, which: fn(&Signals) -> &Mutex<Option<Signal<u32>>>, value: u32) {
    which(&self.signals).lock().unwrap().as_ref().unwrap().set(value);
    self.tree.pass_headless(&mut self.app);
  }

  fn says(&self, text: &str) -> bool {
    let layout = self.tree.last_layout().expect("laid out").clone();
    self
      .tree
      .resolve_quads(&layout)
      .iter()
      .any(|quad| matches!(&quad.content, QuadContent::Text { text: drawn, .. } if drawn == text))
  }

  fn inside_width(&mut self) -> f32 {
    self
      .tree
      .get_element_by_id_mut("inside")
      .and_then(|element| element.bounds())
      .expect("the modal's content is laid out")
      .width
  }
}

#[test]
fn a_component_beside_an_open_modal_renders_again_and_the_modal_stays_as_it_is() {
  let mut stage = Stage::new();
  assert!(stage.says("count 0") && stage.says("title 0") && stage.says("row 10"));
  for tick in 1..=5 {
    stage.set(|signals| &signals.beside, tick);
    assert!(
      stage.says("count 0") && stage.says("row 10"),
      "after {tick} renders beside it"
    );
  }
}

#[test]
fn what_an_open_modal_holds_shows_its_changes_while_what_is_beside_it_renders() {
  let mut stage = Stage::new();
  stage.set(|signals| &signals.beside, 1);
  stage.set(|signals| &signals.inside, 7);
  assert!(stage.says("count 7"), "its own component rendered again");
  stage.set(|signals| &signals.beside, 2);
  assert!(stage.says("count 7"), "and stays so");
  stage.set(|signals| &signals.page, 3);
  assert!(
    stage.says("title 3") && stage.says("count 7"),
    "its owner rendered again"
  );
  stage.set(|signals| &signals.beside, 3);
  stage.set(|signals| &signals.inside, 8);
  assert!(stage.says("count 8") && stage.says("title 3"));
}

#[test]
fn an_open_modal_kept_as_it_was_follows_the_window() {
  let mut stage = Stage::new();
  let wide = stage.inside_width();
  stage.tree.resize(500, 400);
  stage.set(|signals| &signals.beside, 1);
  let narrow = stage.inside_width();
  assert!(narrow < wide, "{narrow} in a narrower window, {wide} before");
  stage.tree.resize(800, 600);
  stage.set(|signals| &signals.beside, 2);
  assert_eq!(stage.inside_width(), wide);
}
