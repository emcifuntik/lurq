//! A Rust app with a JS panel: they share a signal (the filter) and a `Db` object with its Rust side.
//! `cargo run -p lurq_js --example notes`.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, wgpu_render::WgpuRenderEngine, winit_shell::WinitWindow},
  components::{Column, Row, Text},
  core::Signal,
  node::Element,
};

#[derive(Clone, Debug, lurq_js::FromJs, lurq_js::IntoJs)]
struct Note {
  title: String,
  pinned: bool,
}

/// The app's notes: Rust keeps a clone, JS gets the same one from `"app"`.
#[derive(Clone)]
struct Db {
  notes: Arc<Mutex<Vec<Note>>>,
  count: Signal<f64>,
}

impl PartialEq for Db {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.notes, &other.notes)
  }
}

#[lurq_js::methods]
impl Db {
  fn save(&self, note: Note) -> Result<usize, String> {
    if note.title.trim().is_empty() {
      return Err("a note has a title".into());
    }
    let mut notes = self.notes.lock().unwrap();
    notes.push(note);
    self.count.set(notes.len() as f64);
    Ok(notes.len())
  }

  fn find(&self, filter: String) -> Vec<Note> {
    let filter = filter.to_lowercase();
    let notes = self.notes.lock().unwrap();
    notes
      .iter()
      .filter(|note| note.title.to_lowercase().contains(&filter))
      .cloned()
      .collect()
  }

  #[get]
  fn count(&self) -> Signal<f64> {
    self.count.clone()
  }
}

struct Main {
  filter: Signal<String>,
}

impl Component for Main {
  type Props = Db;

  fn create(ctx: &mut Ctx) -> Self {
    Main {
      filter: ctx.signal(String::new()),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let db = ctx.props::<Db>().clone();
    let count = db.count.get();
    let filter = self.filter.get();
    let shown = db.find(filter.clone());
    let mut list = Column::new()
      .spacing(6.0)
      .child(Text::new("Written in Rust"))
      .child(Text::new(&format!("{count} notes, filter \"{filter}\"")));
    for note in shown {
      list = list.child(Text::new(&format!(
        "{} {}",
        if note.pinned { "*" } else { "-" },
        note.title
      )));
    }
    Row::new()
      .spacing(24.0)
      .padding(24.0)
      .child(list.width(220.0))
      .child(lurq_js::Js::new("notes.tsx", "Notes").signal("filter", self.filter.clone()))
  }
}

fn main() {
  let db = Db {
    notes: Arc::default(),
    count: Signal::new(0.0),
  };
  let mut app = App::new();
  let runtime = lurq_js::Runtime::new()
    .modules(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/ui"))
    // Edit a module while it runs: it loads again.
    .hot_reload(cfg!(debug_assertions))
    .object("db", db.clone())
    .console(|level, text| println!("[js {level:?}] {text}"));
  if let Err(error) = runtime.write_types(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/ui/app.d.ts")) {
    eprintln!("app.d.ts was not written: {error}");
  }
  runtime.install(&mut app);

  let mut tree = Tree::new();
  tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
  tree.mount_root::<Main>(&mut app, db);
  WinitWindow::new(app, tree)
    .with_title("lurq_js: notes")
    .with_size(720, 420)
    .run();
}
