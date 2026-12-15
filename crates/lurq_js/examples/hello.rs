//! A Rust app with a JS component among its own: `cargo run -p lurq_js --example hello`.

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, wgpu_render::WgpuRenderEngine, winit_shell::WinitWindow},
  components::{Column, Text},
  node::Element,
};

struct Main;

impl Component for Main {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Main
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new()
      .spacing(12.0)
      .padding(24.0)
      .child(Text::new("Written in Rust"))
      .child(lurq_js::Js::new("hello.tsx", "Hello"))
  }
}

fn main() {
  let mut app = App::new();
  lurq_js::Runtime::new()
    .modules(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/ui"))
    // Edit a module while it runs: it loads again.
    .hot_reload(cfg!(debug_assertions))
    .console(|level, text| println!("[js {level:?}] {text}"))
    .install(&mut app);

  let mut tree = Tree::new();
  tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
  tree.mount_root::<Main>(&mut app, ());
  WinitWindow::new(app, tree)
    .with_title("lurq_js: hello")
    .with_size(480, 200)
    .run();
}
