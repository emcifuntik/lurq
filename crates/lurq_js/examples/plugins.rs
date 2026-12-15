//! A Rust app with an extension point and two plugins, each in a QuickJS runtime of its own: `clock` adds a button and a
//! face the app places by name, `spin` adds a button that loops forever when pressed, which its time limit stops and the
//! app unloads. `cargo run -p lurq_js --example plugins`.

use std::{
  collections::HashMap,
  sync::{Arc, Mutex},
  time::Duration,
};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, wgpu_render::WgpuRenderEngine, winit_shell::WinitWindow},
  components::{Column, Text},
  core::Signal,
  node::Element,
};
use lurq_js::{Js, JsModule, Plugin};

/// What the app lets the clock plugin save into.
#[derive(Clone)]
struct Notes {
  saved: Signal<String>,
}

#[lurq_js::methods]
impl Notes {
  fn save(&self, text: String) {
    self.saved.set(text);
  }
}

impl PartialEq for Notes {
  fn eq(&self, other: &Self) -> bool {
    self.saved.id() == other.saved.id()
  }
}

struct Main;

impl Component for Main {
  type Props = Notes;

  fn create(_ctx: &mut Ctx) -> Self {
    Main
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let notes = ctx.props::<Notes>().clone();
    Column::new()
      .spacing(16.0)
      .padding(24.0)
      .child(Text::new(
        "Written in Rust: the toolbar is the app's, its buttons the plugins'",
      ))
      .child(Js::new("toolbar.tsx", "Toolbar"))
      .child(Js::named("clock.face").fallback(|| Text::new("The clock plugin is not loaded").into()))
      .child(Text::new(&format!("Last saved by a plugin: {}", notes.saved.get())))
  }
}

fn main() {
  let notes = Notes {
    saved: Signal::new(String::from("nothing yet")),
  };
  let mut app = App::new();
  let runtime = lurq_js::Runtime::new()
    .modules(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/plugins"))
    // Edit a module while it runs: it loads again.
    .hot_reload(cfg!(debug_assertions))
    .object("notes", notes.clone())
    .console(|level, text| println!("[js {level:?}] {text}"));
  if let Err(error) = runtime.write_types(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/plugins/app.d.ts")) {
    eprintln!("app.d.ts was not written: {error}");
  }
  let js = runtime.install(&mut app);
  js.extension_point("toolbar.button");

  let loaded: Arc<Mutex<HashMap<String, JsModule>>> = Arc::default();
  let (unloading, handle) = (loaded.clone(), js.clone());
  js.on_plugin_error(move |plugin, why| {
    println!("plugin {plugin} failed, and is unloaded: {why}");
    if let Some(module) = unloading.lock().unwrap().remove(plugin) {
      handle.unload(&module);
    }
  });
  let plugins = [
    (
      "clock",
      Plugin::new("clock")
        .grant_object("notes")
        .grant_extension_point("toolbar.button")
        .memory_limit(16 << 20)
        .time_limit(Duration::from_millis(100)),
    ),
    (
      "spin",
      Plugin::new("spin")
        .grant_extension_point("toolbar.button")
        .time_limit(Duration::from_millis(100)),
    ),
  ];
  for (name, plugin) in plugins {
    match js.load_with(format!("plugins/{name}.tsx"), plugin) {
      Ok(module) => {
        loaded.lock().unwrap().insert(name.to_owned(), module);
      }
      Err(error) => eprintln!("{name} did not load: {error}"),
    }
  }

  let mut tree = Tree::new();
  tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
  tree.mount_root::<Main>(&mut app, notes);
  WinitWindow::new(app, tree)
    .with_title("lurq_js: plugins")
    .with_size(640, 420)
    .run();
}
