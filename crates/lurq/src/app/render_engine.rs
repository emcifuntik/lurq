use raw_window_handle::{DisplayHandle, WindowHandle};

#[cfg(feature = "perf_profile")]
use crate::app::profile_types::RenderProfile;
use crate::layout::render_list::RenderList;

/// How a wait for a window's frame slot ([`RenderEngine::wait_for_frame_slot`]) ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotWait {
  /// The swapchain can take the next frame, or the engine cannot tell.
  Ready,
  /// The timeout passed first.
  TimedOut,
  /// The interrupt was raised first: the slot is to be waited for again.
  Interrupted,
}

/// What cuts a wait for a frame slot short ([`RenderEngine::wait_for_frame_slot`]).
///
/// It stays raised until a wait sees it: one raised before the wait starts ends it at once. On Windows it is an
/// event, which an engine waits on beside its swapchain's waitable ([`wait_with`](Self::wait_with)).
pub struct SlotInterrupt {
  #[cfg(windows)]
  event: windows::Win32::Foundation::HANDLE,
  #[cfg(not(windows))]
  raised: (std::sync::Mutex<bool>, std::sync::Condvar),
}

// SAFETY: the event is a kernel object, which any thread may set and wait on.
#[cfg(windows)]
unsafe impl Send for SlotInterrupt {}
// SAFETY: as above.
#[cfg(windows)]
unsafe impl Sync for SlotInterrupt {}

impl Default for SlotInterrupt {
  fn default() -> Self {
    Self::new()
  }
}

impl SlotInterrupt {
  pub fn new() -> Self {
    #[cfg(windows)]
    {
      // Auto-reset: the wait that sees it lowers it.
      // SAFETY: no name and no security attributes; the handle is closed on drop.
      let event = unsafe { windows::Win32::System::Threading::CreateEventW(None, false, false, None) }
        .expect("lurq could not make an event for its render thread");
      Self { event }
    }
    #[cfg(not(windows))]
    {
      Self {
        raised: Default::default(),
      }
    }
  }

  /// Ends the wait in progress, or the next one.
  pub fn raise(&self) {
    #[cfg(windows)]
    // SAFETY: the event is open while `self` is.
    unsafe {
      let _ = windows::Win32::System::Threading::SetEvent(self.event);
    }
    #[cfg(not(windows))]
    {
      *self.raised.0.lock().unwrap_or_else(|error| error.into_inner()) = true;
      self.raised.1.notify_all();
    }
  }

  /// Waits, for at most `timeout`, until it is raised, and lowers it: whether it was.
  pub fn wait(&self, timeout: std::time::Duration) -> bool {
    #[cfg(windows)]
    {
      // SAFETY: the event is open while `self` is.
      let result = unsafe { windows::Win32::System::Threading::WaitForSingleObject(self.event, millis(timeout)) };
      result == windows::Win32::Foundation::WAIT_OBJECT_0
    }
    #[cfg(not(windows))]
    {
      let (lock, changed) = &self.raised;
      let (mut raised, _) = changed
        .wait_timeout_while(
          lock.lock().unwrap_or_else(|error| error.into_inner()),
          timeout,
          |raised| !*raised,
        )
        .unwrap_or_else(|error| error.into_inner());
      std::mem::take(&mut *raised)
    }
  }

  /// Waits, for at most `timeout`, on `waitable` (a swapchain's frame latency object) and on the interrupt at
  /// once. Both raised: the waitable is taken, and the interrupt stays raised.
  ///
  /// # Safety
  ///
  /// `waitable` is a handle the system can wait on, open until this returns.
  #[cfg(windows)]
  pub unsafe fn wait_with(&self, waitable: std::os::windows::io::RawHandle, timeout: std::time::Duration) -> SlotWait {
    use windows::Win32::{
      Foundation::{HANDLE, WAIT_OBJECT_0},
      System::Threading::WaitForMultipleObjects,
    };
    let handles = [HANDLE(waitable), self.event];
    // SAFETY: both handles are open, by the caller's word and while `self` is.
    let result = unsafe { WaitForMultipleObjects(&handles, false, millis(timeout)) };
    if result == WAIT_OBJECT_0 {
      SlotWait::Ready
    } else if result.0 == WAIT_OBJECT_0.0 + 1 {
      SlotWait::Interrupted
    } else {
      SlotWait::TimedOut
    }
  }
}

#[cfg(windows)]
impl Drop for SlotInterrupt {
  fn drop(&mut self) {
    // SAFETY: made in `new`, closed once.
    unsafe {
      let _ = windows::Win32::Foundation::CloseHandle(self.event);
    }
  }
}

#[cfg(windows)]
fn millis(timeout: std::time::Duration) -> u32 {
  // `INFINITE` is `u32::MAX`: a timeout that long is as good as none.
  u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1)
}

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
  /// The engine draws a window of lurq's own tooling (DevTools), not one of the app's: it runs none of the app's
  /// additions to its frames (a `WgpuFrameExtension`). Told once, as the tree is given the engine.
  fn draws_tooling(&mut self) {}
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

  /// Waits, for at most `timeout`, until the window's swapchain can take a frame without waiting: the frame
  /// presented last has gone to the display. The acquire of the next frame then waits no more. An engine that
  /// cannot tell returns [`SlotWait::Ready`] at once.
  ///
  /// The wait ends early when `interrupt` is raised: the render thread raises it when work comes for any of its
  /// windows, and waits again once that is done. An engine with a waitable of the system's waits on it and on the
  /// interrupt at once ([`SlotInterrupt::wait_with`]).
  fn wait_for_frame_slot(&mut self, _timeout: std::time::Duration, _interrupt: &SlotInterrupt) -> SlotWait {
    SlotWait::Ready
  }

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
