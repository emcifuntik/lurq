#![cfg(feature = "compiler")]
//! The examples' modules draw without an error box: what `cargo run --example` shows is checked without a window.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx},
  components::Column,
  core::Signal,
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{Js, Runtime};

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");

struct Root;

impl Component for Root {
  type Props = (&'static str, &'static str);

  fn create(_ctx: &mut Ctx) -> Self {
    Root
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let (module, export) = *ctx.props::<(&'static str, &'static str)>();
    let js = Js::new(module, export);
    let js = if module == "notes.tsx" {
      js.signal("filter", Signal::new(String::new()))
    } else {
      js
    };
    Column::new().child(js)
  }
}

fn texts(runtime: Runtime, module: &'static str, export: &'static str) -> Vec<String> {
  let mut app = App::new();
  runtime.install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Root>(&mut app, (module, export));
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  tree
    .painted_quads()
    .into_iter()
    .filter_map(|quad| match quad.content {
      QuadContent::Text { text, .. } => Some(text),
      _ => None,
    })
    .collect()
}

fn no_error_box(texts: &[String]) {
  assert!(
    !texts
      .iter()
      .any(|text| text.contains('\u{203a}') || text.starts_with('<')),
    "{texts:?}"
  );
}

#[test]
fn hello_draws() {
  let texts = texts(Runtime::new().modules(format!("{EXAMPLES}/ui")), "hello.tsx", "Hello");
  no_error_box(&texts);
  assert!(texts.iter().any(|text| text == "Hello from JavaScript"), "{texts:?}");
}

#[test]
fn the_todo_list_draws_its_both_forms() {
  let texts = texts(
    Runtime::new().modules(format!("{EXAMPLES}/todos")),
    "main.tsx",
    "default",
  );
  no_error_box(&texts);
  assert!(texts.iter().any(|text| text == "Todos"), "{texts:?}");
  assert!(
    texts.iter().any(|text| text == "Kept while the app runs: 0 s"),
    "{texts:?}"
  );
}

#[derive(Clone, lurq_js::FromJs, lurq_js::IntoJs)]
struct Note {
  title: String,
  pinned: bool,
}

/// The notes example's `Db`, as JS sees it.
#[derive(Clone)]
struct Db {
  notes: Arc<Mutex<Vec<Note>>>,
  count: Signal<f64>,
}

#[lurq_js::methods]
impl Db {
  fn save(&self, note: Note) -> usize {
    let mut notes = self.notes.lock().unwrap();
    notes.push(note);
    self.count.set(notes.len() as f64);
    notes.len()
  }

  fn find(&self, _filter: String) -> Vec<Note> {
    self.notes.lock().unwrap().clone()
  }

  #[get]
  fn count(&self) -> Signal<f64> {
    self.count.clone()
  }
}

#[test]
fn the_notes_panel_draws() {
  let db = Db {
    notes: Arc::default(),
    count: Signal::new(0.0),
  };
  let texts = texts(
    Runtime::new().modules(format!("{EXAMPLES}/ui")).object("db", db),
    "notes.tsx",
    "Notes",
  );
  no_error_box(&texts);
  assert!(texts.iter().any(|text| text == "0 notes in the Rust Db"), "{texts:?}");
}
