use std::sync::{Arc, Mutex};

use lurq::{
  app::{Tree, component::Component, ctx::Ctx},
  core::{Memo, Signal},
  node::Element,
};

use crate::support::run_pass;

/// The signal a component's memo is made from, compared by identity.
#[derive(Clone, Debug, lurq::DevtoolsInspectable)]
struct Source(Signal<i32>);

impl PartialEq for Source {
  fn eq(&self, other: &Self) -> bool {
    self.0.id() == other.0.id()
  }
}

/// Keeps its memo and shows it.
struct Doubled {
  doubled: Memo<i32>,
}

impl Component for Doubled {
  type Props = Source;

  fn create(ctx: &mut Ctx) -> Self {
    let source = ctx.props::<Source>().0.clone();
    Self {
      doubled: ctx.memo(move || source.get() * 2),
    }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    lurq::components::Text::new(&format!("{}", self.doubled.get()))
  }
}

#[test]
fn a_memo_kept_by_its_component_renders_its_new_value() {
  let source = Signal::new(1);
  let mut tree = Tree::new();
  tree.mount_root::<Doubled>(&mut lurq::app::App::new(), Source(source.clone()));
  assert_eq!(tree.root().unwrap().text_content(), Some("2"));

  source.set(5);
  run_pass(&mut tree);

  assert_eq!(tree.root().unwrap().text_content(), Some("10"));
}

/// What an effect saw of a memo, shared with the test.
#[derive(Clone, Debug, lurq::DevtoolsInspectable)]
struct Seen(Arc<Mutex<Vec<i32>>>);

impl PartialEq for Seen {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

/// Keeps no handle of its memo: only the effect that reads it holds a clone.
struct Watcher;

impl Component for Watcher {
  type Props = (Source, Seen);

  fn create(ctx: &mut Ctx) -> Self {
    let (source, seen) = ctx.props::<(Source, Seen)>().clone();
    let source = source.0;
    let doubled = ctx.memo(move || source.get() * 2);
    let seen = seen.0;
    ctx.on_effect(move || seen.lock().unwrap().push(doubled.get()));
    Self
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Element::new()
  }
}

/// The context does not keep a memo, with or without `devtools`: a memo lives as long as a handle of it.
#[test]
fn a_memo_held_by_an_effect_alone_keeps_recomputing() {
  let source = Signal::new(1);
  let seen = Arc::new(Mutex::new(Vec::new()));
  let mut tree = Tree::new();
  tree.mount_root::<Watcher>(&mut lurq::app::App::new(), (Source(source.clone()), Seen(seen.clone())));

  source.set(4);
  run_pass(&mut tree);

  assert_eq!(*seen.lock().unwrap(), vec![2, 8]);
}
