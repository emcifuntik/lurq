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

/// The plugins example's notes, as its plugins reach them.
#[derive(Clone)]
struct PluginNotes;

#[lurq_js::methods]
impl PluginNotes {
  fn save(&self, _text: String) {}
}

#[test]
fn the_plugins_toolbar_lists_both_plugins_buttons() {
  let mut app = App::new();
  let runtime = Runtime::new()
    .modules(format!("{EXAMPLES}/plugins"))
    .object("notes", PluginNotes);
  // What the example writes when it runs: checked in, for tsc to check its modules with.
  let types = format!("{EXAMPLES}/plugins/app.d.ts");
  let before = std::fs::read_to_string(&types).unwrap_or_default();
  runtime.write_types(&types).expect("app.d.ts is written");
  assert_eq!(
    std::fs::read_to_string(&types).unwrap(),
    before,
    "examples/plugins/app.d.ts is now written: commit it"
  );
  let js = runtime.install(&mut app);
  js.extension_point("toolbar.button");
  for name in ["clock", "spin"] {
    js.load_with(
      format!("plugins/{name}.tsx"),
      lurq_js::Plugin::new(name)
        .grant_object("notes")
        .grant_extension_point("toolbar.button"),
    )
    .unwrap_or_else(|error| panic!("{name}: {error}"));
  }
  let mut tree = Tree::new();
  tree.mount_root::<Root>(&mut app, ("toolbar.tsx", "Toolbar"));
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  let texts: Vec<String> = tree
    .painted_quads()
    .into_iter()
    .filter_map(|quad| match quad.content {
      QuadContent::Text { text, .. } => Some(text),
      _ => None,
    })
    .collect();
  no_error_box(&texts);
  assert!(texts.contains(&"Clock 0".to_owned()), "{texts:?}");
  assert!(texts.contains(&"Spin forever".to_owned()), "{texts:?}");
}
