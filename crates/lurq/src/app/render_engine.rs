use raw_window_handle::{DisplayHandle, WindowHandle};

#[cfg(feature = "perf_profile")]
use crate::app::profile_types::RenderProfile;
use crate::layout::render_list::RenderList;

/// A finished CPU-side frame capture: tightly packed RGBA8 pixels.
#[cfg(feature = "screenshot")]
pub struct CapturedFrame {
  pub width: u32,
  pub height: u32,
  pub rgba: Vec<u8>,
}

/// Where a frame capture's pixels go once read back from the GPU.
///
/// `Bytes` completes exactly once — with the pixels, or with an error when the
/// capture is dropped anywhere along the pipeline — so a caller parked on the
/// result is never left waiting. The callback runs on a readback worker
/// thread, never on the event loop.
#[cfg(feature = "screenshot")]
#[derive(Clone)]
pub enum RenderCaptureTarget {
  /// Save a PNG to this path (fire-and-forget; failures are logged).
  Path(std::path::PathBuf),
  /// Hand the raw pixels to this callback.
  Bytes(std::sync::Arc<dyn Fn(Result<CapturedFrame, String>) + Send + Sync>),
}

#[cfg(feature = "screenshot")]
impl RenderCaptureTarget {
  /// Human-readable target for log messages.
  pub fn describe(&self) -> String {
    match self {
      Self::Path(path) => path.display().to_string(),
      Self::Bytes(_) => "<in-memory capture>".to_owned(),
    }
  }

  /// Report a dropped capture: warns for file targets, completes byte
  /// targets with an error so the waiter unblocks.
  pub fn fail(&self, reason: impl Into<String>) {
    let reason = reason.into();
    match self {
      Self::Path(path) => {
        tracing::warn!("dropped frame capture to {}: {reason}", path.display());
      }
      Self::Bytes(callback) => callback(Err(reason)),
    }
  }
}

#[cfg(feature = "screenshot")]
#[derive(Clone)]
pub struct RenderFrameCapture {
  pub x: u32,
  pub y: u32,
  pub width: u32,
  pub height: u32,
  pub target: RenderCaptureTarget,
  pub window_clip: Option<RenderFrameCaptureWindowClip>,
}

#[cfg(feature = "screenshot")]
#[derive(Clone, Copy)]
pub struct RenderFrameCaptureWindowClip {
  pub width: f32,
  pub height: f32,
  pub radii: [f32; 4],
}

pub trait RenderEngine {
  /// Static toolkit backend identity; excludes document or adapter names.
  fn profile_backend(&self) -> &'static str {
    "custom"
  }
  #[cfg(feature = "perf_profile")]
  fn set_profile_context(&mut self, _context: crate::app::profiler::ProfileContext) {}
  fn resize(&mut self, width: u32, height: u32);
  /// The window's physical pixels to one logical pixel (1.5 at a scale of 150%), told by the tree before each
  /// frame.
  fn set_scale_factor(&mut self, _scale_factor: f32) {}
  /// Whether what the frame leaves undrawn shows what is under the window: the window was made transparent. The
  /// engine presents with alpha, premultiplied, where the platform lets it; the frame's clear colour is nothing.
  /// Told by the tree before each frame; it is the same for the life of
  /// the window, and an engine reads it as it makes its surface.
  fn set_transparent(&mut self, _transparent: bool) {}
  /// Whether the window's frames are presented with their alpha: `Some(true)` for a surface that takes it,
  /// `Some(false)` for an opaque one (the window is not transparent, the platform or the backend gives no surface
  /// with alpha, or the composition could not be made), and `None` until the surface is made. It may be asked
  /// before the engine is told the window is transparent. The tree clears a transparent window's frame to nothing only
  /// while it is not `Some(false)`, and to the window's page otherwise, which an opaque surface shows. An engine that
  /// does not say is taken to present no alpha.
  fn presents_alpha(&self) -> Option<bool> {
    Some(false)
  }
  /// The engine draws a window of lurq's own tooling (DevTools), not one of the app's: it runs none of the app's
  /// additions to its frames (a `WgpuFrameExtension`). Told once, as the tree is given the engine.
  fn draws_tooling(&mut self) {}
  /// The window's Metal layer, told before each frame by lurq's render thread on macOS: an engine that was moved
  /// there makes its surface of it, for the window's view may be asked for a layer on the main thread alone. It is
  /// the same one until the window's surface is released ([`release_window_surface`](Self::release_window_surface)).
  /// An engine that draws on the UI thread is told none, and makes its surface of the window's handle.
  #[cfg(all(target_os = "macos", feature = "wgpu"))]
  fn set_window_layer(&mut self, _layer: &crate::app::window_layer::WindowLayer) {}
  /// On macOS, told before a frame the UI thread waits for: where the frame is of another size than the one before,
  /// the engine does not present it, and leaves that to [`take_present`](Self::take_present). The UI thread presents
  /// it with the window's new size, in one transaction of Core Animation's, which is a thread's own; presented
  /// apart, the frame is seen stretched to the size before or after it.
  #[cfg(all(target_os = "macos", feature = "wgpu"))]
  fn leave_present(&mut self) {}
  /// The present of the frame just rendered, where the engine left it
  /// ([`leave_present`](Self::leave_present)). It is run once, before the engine renders again.
  #[cfg(all(target_os = "macos", feature = "wgpu"))]
  fn take_present(&mut self) -> Option<Box<dyn FnOnce() + Send>> {
    None
  }
  /// Includes culled canvases, which still need queued drawing and readbacks.
  #[cfg(feature = "canvas")]
  fn prepare_canvases(&mut self, canvases: &[crate::canvas::CanvasHandle]) {
    for canvas in canvases {
      canvas.unsupported();
    }
  }
  fn render(&mut self, list: &RenderList, window: WindowHandle<'_>, display: DisplayHandle<'_>) -> bool;

  #[cfg(feature = "screenshot")]
  fn supports_frame_capture(&self) -> bool {
    false
  }

  #[cfg(feature = "screenshot")]
  fn render_with_capture(
    &mut self,
    list: &RenderList,
    window: WindowHandle<'_>,
    display: DisplayHandle<'_>,
    _capture: Option<RenderFrameCapture>,
  ) -> bool {
    self.render(list, window, display)
  }

  fn release_window_surface(&mut self) {}

  /// Whether the engine draws no more, for its graphics device is lost: the card was reset (a driver that
  /// hung or was updated) or taken away. The tree makes another engine in its place, with what made this
  /// one (`Tree::set_render_engine_factory`).
  fn lost(&self) -> bool {
    false
  }

  fn wants_redraw(&self) -> bool {
    false
  }

  /// This engine, taken out to draw on a thread of its own (see [`Tree::set_render_thread`](
  /// crate::app::runtime::Tree::set_render_thread)), with an engine that was never used left in its place; `None`
  /// for one that draws where it is made. lurq's engines can be taken; one of an app's own draws on the UI thread
  /// unless it says so.
  fn take_send(&mut self) -> Option<Box<dyn RenderEngine + Send>> {
    None
  }

  /// Waits until every frame given to the engine is drawn. An engine that draws as it is told has nothing to wait
  /// for; one that draws on a thread of its own returns once that thread is done with them, or after `timeout`.
  /// Returns whether nothing is left to draw.
  fn finish_frames(&mut self, _timeout: std::time::Duration) -> bool {
    true
  }

  /// Whether the frames given to the engine are drawn after [`render`](Self::render) returns, on a thread of their
  /// own: `render` then says the frame was handed over, and its present comes later.
  fn draws_later(&self) -> bool {
    false
  }

  /// Whether the engine asks for another frame since it last drew: one that draws on a thread of its own could
  /// not draw a frame it was given, or found that it wants the next one, after the tree last asked
  /// [`wants_redraw`](Self::wants_redraw).
  fn redraw_pending(&self) -> bool {
    false
  }

  /// Whether a frame given to the engine now would be drawn at once. One that draws on a thread of its own is not
  /// ready while it draws the frame before or waits for the display to take the next; the tree's pass is then put
  /// off, and the engine wakes the window's loop once it is ready (the loop asks for the frame again).
  fn ready_for_frame(&self) -> bool {
    true
  }

  /// What the system signals when the window's swapchain can take a frame without waiting: a DXGI swapchain's frame
  /// latency waitable object. The render thread waits on the objects of all its windows at once, and tells the
  /// engine when its was signalled ([`frame_slot_taken`](Self::frame_slot_taken)). None: the engine cannot tell, or
  /// its slot is taken already, and it is ready at once.
  ///
  /// The handle stays open until the engine is next called on the thread that draws with it.
  #[cfg(windows)]
  fn frame_slot_waitable(&self) -> Option<std::os::windows::io::RawHandle> {
    None
  }

  /// The render thread waited on the [`frame_slot_waitable`](Self::frame_slot_waitable) and it was signalled: the
  /// acquire of the next frame does not wait on it again. The object counts what it signals, and a second wait
  /// would last a refresh more.
  fn frame_slot_taken(&mut self) {}

  #[cfg(feature = "perf_profile")]
  fn last_profile(&self) -> Option<RenderProfile> {
    None
  }

  /// Counts of the last frame's opacity layers and blurs: passes, copies,
  /// blur draws and pooled textures. None for a backend that does not count
  /// them.
  #[cfg(feature = "perf_profile")]
  fn layer_profile(&self) -> Option<crate::app::profile_types::LayerProfile> {
    None
  }
}

pub type RenderEngineFactory = std::sync::Arc<dyn Fn() -> Box<dyn RenderEngine>>;
