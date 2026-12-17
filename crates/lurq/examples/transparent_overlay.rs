//! A badge over the desktop: a transparent window with no decorations, kept on top, off the taskbar, never
//! activated and letting the mouse through, whose only drawing is a rounded pill. What is around the pill, and through
//! it, is what is under the window.
//!
//! cargo run -p lurq --example transparent_overlay --features winit,wgpu
//! cargo run -p lurq --example transparent_overlay --features winit,wgpu,dx12 -- dx12
//!
//! The window starts hidden and is shown after a moment with `WindowHandle::set_visible`; its native handle is
//! printed. `LURQ_OVERLAY_SECONDS` closes it after that many seconds (it stays until closed otherwise: it takes
//! no mouse, so end it from the terminal). `LURQ_OVERLAY_AT=x,y` puts it there.

use lurq::{
  app::{
    App, Tree, component::Component, ctx::Ctx, render_engine::RenderEngine, wgpu_render::WgpuRenderEngine,
    winit_shell::WinitWindow,
  },
  components::{Column, Row, Text},
  layout::{Alignment, layout_kind::Justify},
  node::{Element, color::Color, dimension::Dimension},
  time::{Duration, Instant},
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 120;

struct Badge;

impl Component for Badge {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    // The root has no background: the window is cleared to nothing around the pill.
    Column::new()
      .width(Dimension::Pct(100.0))
      .height(Dimension::Pct(100.0))
      .align_items(Alignment::Center)
      .justify(Justify::Center)
      .child(
        Row::new()
          .width(260.0)
          .height(72.0)
          .corner_radius(36.0)
          .align_items(Alignment::Center)
          .justify(Justify::Center)
          // Not all of the way opaque: what is under the window shows through the pill, tinted.
          .background(Color::new(37, 99, 235, 192))
          .child(Text::new("UA").color(Color::new(255, 255, 255, 255))),
      )
  }
}

fn engine(dx12: bool) -> Box<dyn RenderEngine> {
  #[cfg(all(windows, feature = "dx12"))]
  if dx12 {
    return Box::new(lurq::app::dx12_render::Dx12RenderEngine::new());
  }
  let _ = dx12;
  Box::new(WgpuRenderEngine::new())
}

fn main() {
  let dx12 = std::env::args().any(|arg| arg == "dx12");
  let seconds = std::env::var("LURQ_OVERLAY_SECONDS")
    .ok()
    .and_then(|seconds| seconds.parse::<f32>().ok());
  let (x, y) = std::env::var("LURQ_OVERLAY_AT")
    .ok()
    .and_then(|at| {
      let (x, y) = at.split_once(',')?;
      Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    })
    .unwrap_or((200, 200));

  let mut app = App::new();
  let mut tree = Tree::new();
  tree.set_render_engine_factory(move || engine(dx12));
  tree.mount_root::<Badge>(&mut app, ());

  let started = Instant::now();
  let mut shown = false;
  WinitWindow::new(app, tree)
    .with_title("transparent overlay")
    .with_size(WIDTH, HEIGHT)
    .with_position(x, y)
    .with_decorations(false)
    .with_transparent(true)
    .with_visible(false)
    .with_always_on_top(true)
    .with_skip_taskbar(true)
    .with_no_activate(true)
    .with_click_through(true)
    .on_tick(move |tree, _| {
      let window = tree.window().handle();
      let elapsed = started.elapsed();
      if !shown && elapsed >= Duration::from_millis(500) {
        shown = true;
        println!("native handle: {:?}", window.raw_window_handle());
        window.set_visible(true);
      }
      if seconds.is_some_and(|seconds| elapsed.as_secs_f32() >= seconds) {
        window.close();
      }
    })
    .run();
}
