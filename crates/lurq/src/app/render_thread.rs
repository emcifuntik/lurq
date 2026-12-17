//! The thread that draws the app's windows.
//!
//! A window's tree lays its frame out on the UI thread and hands the frame's render list to its engine. With a
//! render thread ([`Tree::set_render_thread`](crate::app::runtime::Tree::set_render_thread)) the engine is not on
//! the UI thread: it lives on one thread of the app's, `lurq-render`, with the engines of the app's other windows,
//! and the tree holds a [`ThreadedEngine`] in its place. Encoding, submitting and presenting the frame happen there
//! while the UI thread goes on to the next input and the next frame.
//!
//! One thread for every window, not one each: wgpu's engines share their device with the engines made on the same
//! thread (`WgpuDevice::shared`), and the app's extensions, its viewports' views and a video's textures are of that
//! device.
//!
//! What keeps the two threads apart:
//!
//! - A frame is a copy of the render list: the UI thread builds the next one while the render thread draws this. The
//!   glyph atlas in it is a snapshot (`Arc` pixels).
//! - At most one frame of a window is drawn at a time, and the next one starts when the window's swapchain can take it.
//!   Once a frame is presented the render thread waits for the display to take it
//!   ([`RenderEngine::wait_for_frame_slot`]), and until then the window is not ready
//!   ([`RenderEngine::ready_for_frame`]): the shell starts no pass, and the inputs that come meanwhile go into the next
//!   frame, which is built when it can be shown at once. The render thread wakes the window's loop when it is ready. A
//!   frame built before, and drawn when the display takes it, would show inputs a refresh old.
//! - The first frame after a resize is drawn before the tree goes on (for at most [`SYNC_TIMEOUT`]): during a live
//!   resize Windows stretches the last frame it got until one of the new size is presented.
//! - Canvases are drawn by the app on the UI thread and read by the engine as it draws: a tree that has canvases waits
//!   for its frame to be drawn before it paints them again ([`RenderEngine::finish_frames`]).
//! - Taking the window's surface away waits until the engine let go of it.
//!
//! A panic on the render thread is a fault of lurq's: the next call of any window's engine panics with it.
use std::{
  collections::HashMap,
  sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, mpsc},
  time::Duration,
};

use raw_window_handle::{DisplayHandle, RawDisplayHandle, RawWindowHandle, WindowHandle};

#[cfg(feature = "perf_profile")]
use crate::app::profile_types::{LayerProfile, RenderProfile};
#[cfg(feature = "screenshot")]
use crate::app::render_engine::RenderFrameCapture;
use crate::{
  app::{
    render_engine::{RenderEngine, SlotInterrupt, SlotWait},
    window::WindowWaker,
  },
  layout::render_list::RenderList,
};

/// How long the UI thread waits for a frame it must not go on without (after a resize, before painting canvases
/// again, before handing over the next): long enough for a slow frame, short enough that a hung device does not
/// hang the window. A frame not drawn by then is drawn later; the tree goes on.
pub(crate) const SYNC_TIMEOUT: Duration = Duration::from_millis(250);

/// How long taking the surface away, or letting an engine go, waits for the render thread.
const RELEASE_TIMEOUT: Duration = Duration::from_secs(2);

/// How long the render thread waits for a window's swapchain to take the next frame: a refresh of a slow display,
/// with room. A window that cannot be seen may not be taken frames from at all.
const SLOT_TIMEOUT: Duration = Duration::from_millis(50);

type SendEngine = Box<dyn RenderEngine + Send>;

/// A window's handles, moved to the render thread with a frame.
///
/// The window outlives every frame drawn with them: the tree takes the surface away from the engine, and waits
/// for that, before its window is closed.
#[derive(Clone, Copy)]
struct Handles {
  window: RawWindowHandle,
  display: RawDisplayHandle,
}

// SAFETY: the raw handles are an `HWND` (or the platform's like it) and its display, which may be used from any
// thread to make a surface and present to it; see `Handles` for why they outlive the frames that carry them.
unsafe impl Send for Handles {}

struct Frame {
  list: RenderList,
  handles: Handles,
  #[cfg(feature = "canvas")]
  canvases: Vec<crate::canvas::CanvasHandle>,
  #[cfg(feature = "screenshot")]
  capture: Option<RenderFrameCapture>,
}

enum Job {
  Add {
    id: u64,
    engine: SendEngine,
    window: Arc<Window>,
  },
  Remove(u64),
  Resize(u64, u32, u32),
  Scale(u64, f32),
  #[cfg(feature = "perf_profile")]
  Profile(u64, crate::app::profiler::ProfileContext),
  Frame(u64, Box<Frame>),
  Release(u64),
}

/// What a window's engine on the render thread tells its tree.
#[derive(Default)]
struct State {
  /// Frames handed over, and of them drawn (or failed).
  given: u64,
  drawn: u64,
  /// Requests to take the surface away, and of them done.
  releases_asked: u64,
  released: u64,
  /// Whether the engine was let go of on the render thread.
  removed: bool,
  /// Whether the last frame drawn was presented.
  last_rendered: bool,
  /// The engine's `wants_redraw` after its last frame.
  wants_redraw: bool,
  /// A frame failed or the engine wants another, since a frame was last handed over.
  pending: bool,
  /// The last frame was presented, and the render thread has not yet waited for the swapchain to take the next.
  awaiting_slot: bool,
  /// The tree put a frame off for the window was not ready: the loop is woken when it is.
  deferred: bool,
  lost: bool,
  /// The render thread panicked with this.
  failed: Option<String>,
  #[cfg(feature = "perf_profile")]
  profile: Option<RenderProfile>,
  #[cfg(feature = "perf_profile")]
  layers: Option<LayerProfile>,
}

/// One window's side of the render thread.
struct Window {
  state: Mutex<State>,
  changed: Condvar,
  waker: WindowWaker,
}

impl Window {
  fn lock(&self) -> MutexGuard<'_, State> {
    self.state.lock().unwrap_or_else(|error| error.into_inner())
  }

  /// Waits until `done` holds, for at most `timeout`; returns whether it does. Panics with the render thread's
  /// panic.
  fn wait(&self, timeout: Duration, done: impl Fn(&State) -> bool) -> bool {
    let state = self.lock();
    let (state, _) = self
      .changed
      .wait_timeout_while(state, timeout, |state| !done(state) && state.failed.is_none())
      .unwrap_or_else(|error| error.into_inner());
    if let Some(failed) = &state.failed {
      panic!("lurq's render thread panicked: {failed}");
    }
    done(&state)
  }
}

struct Service {
  jobs: mpsc::Sender<Job>,
  /// Raised with every job: a window waiting for its display does not hold up the jobs of the others.
  interrupt: Arc<SlotInterrupt>,
  next_id: std::sync::atomic::AtomicU64,
}

fn service() -> &'static Service {
  static SERVICE: OnceLock<Service> = OnceLock::new();
  SERVICE.get_or_init(|| {
    let (jobs, receiver) = mpsc::channel();
    let interrupt = Arc::new(SlotInterrupt::new());
    tracing::info!(target: "lurq::render_thread", "the app's windows draw on lurq's render thread");
    std::thread::Builder::new()
      .name("lurq-render".into())
      .spawn({
        let interrupt = interrupt.clone();
        move || run(receiver, &interrupt)
      })
      .expect("lurq could not start its render thread");
    Service {
      jobs,
      interrupt,
      next_id: std::sync::atomic::AtomicU64::new(1),
    }
  })
}

fn send(job: Job) {
  // The thread ends only by a panic, which every window waiting on it hears of.
  let service = service();
  let _ = service.jobs.send(job);
  service.interrupt.raise();
}

/// The render thread's loop: the engines of every window, each told its jobs in the order they were sent.
///
/// The windows whose frame was presented wait for their swapchain to take the next one when no job is left. A job
/// that comes meanwhile cuts the wait short ([`SlotInterrupt`]), and the window waits again once the jobs are done.
fn run(receiver: mpsc::Receiver<Job>, interrupt: &SlotInterrupt) {
  let mut engines: HashMap<u64, Drawn> = HashMap::new();
  let windows: Arc<Mutex<Vec<std::sync::Weak<Window>>>> = Arc::default();
  let mut awaiting: Vec<u64> = Vec::new();
  let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    loop {
      let job = match receiver.try_recv() {
        Ok(job) => job,
        Err(mpsc::TryRecvError::Disconnected) => break,
        Err(mpsc::TryRecvError::Empty) => {
          if !awaiting.is_empty() {
            let id = awaiting[0];
            if let Some(drawn) = engines.get_mut(&id)
              && !wait_for_slot(drawn, interrupt)
            {
              continue;
            }
            awaiting.retain(|awaited| *awaited != id);
            continue;
          }
          match receiver.recv() {
            Ok(job) => job,
            Err(_) => break,
          }
        }
      };
      match job {
        Job::Add { id, engine, window } => {
          windows.lock().unwrap().push(Arc::downgrade(&window));
          engines.insert(
            id,
            Drawn {
              engine,
              window,
              #[cfg(feature = "perf_profile")]
              profile: None,
            },
          );
        }
        Job::Remove(id) => {
          // Dropped here: a wgpu engine's extensions are shut down on the thread that drew with them.
          awaiting.retain(|awaited| *awaited != id);
          if let Some(Drawn { engine, window, .. }) = engines.remove(&id) {
            drop(engine);
            window.lock().removed = true;
            window.changed.notify_all();
          }
        }
        Job::Resize(id, width, height) => {
          if let Some(drawn) = engines.get_mut(&id) {
            drawn.engine.resize(width, height);
          }
        }
        Job::Scale(id, scale) => {
          if let Some(drawn) = engines.get_mut(&id) {
            drawn.engine.set_scale_factor(scale);
          }
        }
        #[cfg(feature = "perf_profile")]
        Job::Profile(id, context) => {
          if let Some(drawn) = engines.get_mut(&id) {
            drawn.engine.set_profile_context(context.clone());
            drawn.profile = Some(context);
          }
        }
        Job::Frame(id, frame) => {
          if let Some(drawn) = engines.get_mut(&id)
            && draw(drawn, *frame)
            && !awaiting.contains(&id)
          {
            awaiting.push(id);
          }
        }
        Job::Release(id) => {
          if let Some(drawn) = engines.get_mut(&id) {
            drawn.engine.release_window_surface();
            drawn.window.lock().released += 1;
            drawn.window.changed.notify_all();
          }
        }
      }
    }
  }));
  if let Err(panic) = result {
    let message = panic
      .downcast_ref::<&str>()
      .map(|message| (*message).to_owned())
      .or_else(|| panic.downcast_ref::<String>().cloned())
      .unwrap_or_else(|| "a panic with no message".to_owned());
    for window in windows.lock().unwrap_or_else(|error| error.into_inner()).iter() {
      if let Some(window) = window.upgrade() {
        window.lock().failed = Some(message.clone());
        window.changed.notify_all();
        (window.waker)();
      }
    }
  }
}

/// A window's engine on the render thread.
struct Drawn {
  engine: SendEngine,
  window: Arc<Window>,
  /// The context of the pass whose frame comes next (`Job::Profile`, sent before it).
  #[cfg(feature = "perf_profile")]
  profile: Option<crate::app::profiler::ProfileContext>,
}

/// Draws a window's frame; returns whether it was presented, and the window now waits for its swapchain to take
/// the next.
fn draw(drawn: &mut Drawn, frame: Frame) -> bool {
  let Drawn { engine, window, .. } = drawn;
  #[cfg(feature = "perf_profile")]
  let scope = drawn.profile.as_ref().map(|context| context.begin_render());
  #[cfg(feature = "canvas")]
  engine.prepare_canvases(&frame.canvases);
  // SAFETY: see `Handles`.
  let (window_handle, display_handle) = unsafe {
    (
      WindowHandle::borrow_raw(frame.handles.window),
      DisplayHandle::borrow_raw(frame.handles.display),
    )
  };
  #[cfg(feature = "screenshot")]
  let rendered = engine.render_with_capture(&frame.list, window_handle, display_handle, frame.capture);
  #[cfg(not(feature = "screenshot"))]
  let rendered = engine.render(&frame.list, window_handle, display_handle);
  let wants_redraw = engine.wants_redraw();
  let lost = engine.lost();
  #[cfg(feature = "perf_profile")]
  let (profile, layers) = (engine.last_profile(), engine.layer_profile());
  #[cfg(feature = "perf_profile")]
  if let Some(scope) = scope {
    scope.finish(rendered, profile);
  }
  // The list goes here, not on the UI thread.
  drop(frame.list);
  let wake = {
    let mut state = window.lock();
    state.drawn += 1;
    state.last_rendered = rendered;
    state.wants_redraw = wants_redraw;
    state.lost = lost;
    #[cfg(feature = "perf_profile")]
    {
      state.profile = profile;
      state.layers = layers;
    }
    state.awaiting_slot = rendered;
    if !rendered {
      // Woken below: a frame put off is asked for again now.
      state.deferred = false;
    }
    let wake = !rendered || wants_redraw || lost;
    state.pending |= wake;
    wake
  };
  window.changed.notify_all();
  if wake {
    (window.waker)();
  }
  rendered
}

/// Waits until the window's swapchain can take its next frame, then tells its tree it is ready, waking its loop if
/// it put a frame off. False when a job cut the wait short: the window is still waiting.
fn wait_for_slot(drawn: &mut Drawn, interrupt: &SlotInterrupt) -> bool {
  if drawn.engine.wait_for_frame_slot(SLOT_TIMEOUT, interrupt) == SlotWait::Interrupted {
    return false;
  }
  let wake = {
    let mut state = drawn.window.lock();
    state.awaiting_slot = false;
    std::mem::take(&mut state.deferred)
  };
  drawn.window.changed.notify_all();
  if wake {
    (drawn.window.waker)();
  }
  true
}

/// A window's engine on the render thread, in the tree's place of it.
pub(crate) struct ThreadedEngine {
  id: u64,
  window: Arc<Window>,
  backend: &'static str,
  #[cfg(feature = "screenshot")]
  supports_capture: bool,
  #[cfg(feature = "canvas")]
  canvases: Vec<crate::canvas::CanvasHandle>,
  scale_factor: Option<f32>,
  /// The next frame is the first of a size: it is drawn before the tree goes on.
  sync_next: bool,
}

impl ThreadedEngine {
  /// Moves `engine` to the render thread. `waker` wakes the window's loop when the engine wants another frame.
  pub(crate) fn new(engine: SendEngine, waker: WindowWaker) -> Self {
    let backend = engine.profile_backend();
    #[cfg(feature = "screenshot")]
    let supports_capture = engine.supports_frame_capture();
    let window = Arc::new(Window {
      state: Mutex::default(),
      changed: Condvar::new(),
      waker,
    });
    let service = service();
    let id = service.next_id.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    send(Job::Add {
      id,
      engine,
      window: window.clone(),
    });
    Self {
      id,
      window,
      backend,
      #[cfg(feature = "screenshot")]
      supports_capture,
      #[cfg(feature = "canvas")]
      canvases: Vec::new(),
      scale_factor: None,
      sync_next: true,
    }
  }

  fn hand_over(
    &mut self,
    list: &RenderList,
    window: WindowHandle<'_>,
    display: DisplayHandle<'_>,
    #[cfg(feature = "screenshot")] capture: Option<RenderFrameCapture>,
  ) -> bool {
    // The frame before is drawn first: one frame of a window at a time.
    if !self.window.wait(SYNC_TIMEOUT, |state| state.drawn == state.given) {
      #[cfg(feature = "screenshot")]
      if let Some(capture) = capture {
        capture.target.fail("the frame before it was not drawn in time");
      }
      // Not drawn: the tree asks again.
      return false;
    }
    let frame = Frame {
      list: list.clone(),
      handles: Handles {
        window: window.as_raw(),
        display: display.as_raw(),
      },
      #[cfg(feature = "canvas")]
      canvases: std::mem::take(&mut self.canvases),
      #[cfg(feature = "screenshot")]
      capture,
    };
    let given = {
      let mut state = self.window.lock();
      state.given += 1;
      state.pending = false;
      state.given
    };
    send(Job::Frame(self.id, Box::new(frame)));
    if std::mem::take(&mut self.sync_next) {
      let drawn = self.window.wait(SYNC_TIMEOUT, |state| state.drawn >= given);
      return !drawn || self.window.lock().last_rendered;
    }
    true
  }
}

impl Drop for ThreadedEngine {
  fn drop(&mut self) {
    send(Job::Remove(self.id));
    // An engine made in this one's place (a lost device's) asks for the device once this one let go of it: the
    // jobs are done in order, so it is let go of before the next engine draws. Waiting here keeps the window
    // from closing while its engine still holds the surface.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      self.window.wait(RELEASE_TIMEOUT, |state| state.removed)
    }));
  }
}

impl RenderEngine for ThreadedEngine {
  fn profile_backend(&self) -> &'static str {
    self.backend
  }

  #[cfg(feature = "perf_profile")]
  fn set_profile_context(&mut self, context: crate::app::profiler::ProfileContext) {
    // The engine's phases go to the window's render thread's slot, for this pass's frame.
    send(Job::Profile(self.id, context.for_render_thread()));
  }

  fn resize(&mut self, width: u32, height: u32) {
    self.sync_next = true;
    send(Job::Resize(self.id, width, height));
  }

  fn set_scale_factor(&mut self, scale_factor: f32) {
    if self.scale_factor != Some(scale_factor) {
      self.scale_factor = Some(scale_factor);
      send(Job::Scale(self.id, scale_factor));
    }
  }

  fn draws_tooling(&mut self) {
    // Told to the engine before it is moved here (`Tree::engine_of`).
  }

  #[cfg(feature = "canvas")]
  fn prepare_canvases(&mut self, canvases: &[crate::canvas::CanvasHandle]) {
    self.canvases.clear();
    self.canvases.extend(canvases.iter().cloned());
  }

  fn render(&mut self, list: &RenderList, window: WindowHandle<'_>, display: DisplayHandle<'_>) -> bool {
    self.hand_over(
      list,
      window,
      display,
      #[cfg(feature = "screenshot")]
      None,
    )
  }

  #[cfg(feature = "screenshot")]
  fn supports_frame_capture(&self) -> bool {
    self.supports_capture
  }

  #[cfg(feature = "screenshot")]
  fn render_with_capture(
    &mut self,
    list: &RenderList,
    window: WindowHandle<'_>,
    display: DisplayHandle<'_>,
    capture: Option<RenderFrameCapture>,
  ) -> bool {
    self.hand_over(list, window, display, capture)
  }

  fn release_window_surface(&mut self) {
    let asked = {
      let mut state = self.window.lock();
      state.releases_asked += 1;
      state.releases_asked
    };
    send(Job::Release(self.id));
    self.window.wait(RELEASE_TIMEOUT, |state| state.released >= asked);
    self.sync_next = true;
  }

  fn lost(&self) -> bool {
    self.window.lock().lost
  }

  fn wants_redraw(&self) -> bool {
    let state = self.window.lock();
    state.wants_redraw || state.pending
  }

  fn draws_later(&self) -> bool {
    true
  }

  fn ready_for_frame(&self) -> bool {
    // The first frame of a size goes at once: Windows stretches the last one until it is presented.
    if self.sync_next {
      return true;
    }
    let mut state = self.window.lock();
    // The pass hears of the render thread's panic as it hands its frame over.
    if state.failed.is_some() {
      return true;
    }
    let ready = state.drawn == state.given && !state.awaiting_slot;
    if !ready {
      state.deferred = true;
    }
    ready
  }

  fn finish_frames(&mut self, timeout: Duration) -> bool {
    self.window.wait(timeout, |state| state.drawn == state.given)
  }

  fn redraw_pending(&self) -> bool {
    let state = self.window.lock();
    if let Some(failed) = &state.failed {
      panic!("lurq's render thread panicked: {failed}");
    }
    state.pending
  }

  /// The render profile of the last frame drawn, which may be the one before the pass's own: a profiling session
  /// gets each frame's in its pass's sample (`ProfileContext::begin_render`).
  #[cfg(feature = "perf_profile")]
  fn last_profile(&self) -> Option<RenderProfile> {
    self.window.lock().profile
  }

  #[cfg(feature = "perf_profile")]
  fn layer_profile(&self) -> Option<LayerProfile> {
    self.window.lock().layers
  }
}

#[cfg(test)]
mod tests;
