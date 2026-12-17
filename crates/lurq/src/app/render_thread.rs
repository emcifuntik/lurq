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
//!   ([`RenderEngine::frame_slot_waitable`]), and until then the window is not ready
//!   ([`RenderEngine::ready_for_frame`]): the shell starts no pass, and the inputs that come meanwhile go into the next
//!   frame, which is built when it can be shown at once. The render thread wakes the window's loop when it is ready. A
//!   frame built before, and drawn when the display takes it, would show inputs a refresh old.
//! - The first frame after a resize is drawn before the tree goes on (for at most [`SYNC_TIMEOUT`]): during a live
//!   resize Windows stretches the last frame it got until one of the new size is presented.
//! - Canvases are drawn by the app on the UI thread and read by the engine as it draws: a tree that has canvases waits
//!   for its frame to be drawn before it paints them again ([`RenderEngine::finish_frames`]).
//! - Taking the window's surface away waits until the engine let go of it.
//!
//! A panic on the render thread is a fault of lurq's: the next call of any window's engine panics with it, a window's
//! made after it too.
use std::{
  collections::HashMap,
  sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, mpsc},
  time::{Duration, Instant},
};

use raw_window_handle::{DisplayHandle, RawDisplayHandle, RawWindowHandle, WindowHandle};

#[cfg(feature = "perf_profile")]
use crate::app::profile_types::{LayerProfile, RenderProfile};
#[cfg(feature = "screenshot")]
use crate::app::render_engine::RenderFrameCapture;
use crate::{
  app::{render_engine::RenderEngine, window::WindowWaker},
  layout::render_list::RenderList,
};

/// How long the UI thread waits for a frame it must not go on without (after a resize, before painting canvases
/// again, before handing over the next): long enough for a slow frame, short enough that a hung device does not
/// hang the window. A frame not drawn by then is drawn later; the tree goes on.
pub(crate) const SYNC_TIMEOUT: Duration = Duration::from_millis(250);

/// How long the UI thread waits for a window's first frame on a surface, before it shows the window: that frame
/// makes the device, the swapchain and the pipelines, which on a cold start take longer than a frame does.
const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(2);

/// How long taking the surface away, or letting an engine go, waits for the render thread.
const RELEASE_TIMEOUT: Duration = Duration::from_secs(2);

/// How long the render thread waits for a window's swapchain to take the next frame: a refresh of a slow display,
/// with room. A window that cannot be seen may not be taken frames from at all.
const SLOT_TIMEOUT: Duration = Duration::from_millis(50);

/// [`SLOT_TIMEOUT`], or a test's: a display a test holds is held until it lets it go, unless the test is of the
/// timeout.
fn slot_timeout() -> Duration {
  #[cfg(test)]
  if let Some(timeout) = tests::slot_timeout() {
    return timeout;
  }
  SLOT_TIMEOUT
}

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
  Transparent(u64, bool),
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
  /// The engine's `presents_alpha` after its last frame: `None` until it has made its surface.
  presents_alpha: Option<bool>,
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
      .wait_timeout_while(state, timeout, |state| !done(state) && state.failed().is_none())
      .unwrap_or_else(|error| error.into_inner());
    if let Some(failed) = state.failed() {
      panic!("lurq's render thread panicked: {failed}");
    }
    done(&state)
  }
}

/// The render thread's panic, once it panicked: a window made after it, which the thread never heard of, hears of it
/// here.
static FAILED: OnceLock<String> = OnceLock::new();

impl State {
  fn failed(&self) -> Option<&str> {
    self.failed.as_deref().or_else(|| FAILED.get().map(String::as_str))
  }
}

struct Service {
  jobs: mpsc::Sender<Job>,
  /// Raised with every job: a window waiting for its display does not hold up the jobs of the others.
  #[cfg(windows)]
  interrupt: Arc<Interrupt>,
  next_id: std::sync::atomic::AtomicU64,
}

fn service() -> &'static Service {
  static SERVICE: OnceLock<Service> = OnceLock::new();
  SERVICE.get_or_init(|| {
    let (jobs, receiver) = mpsc::channel();
    #[cfg(windows)]
    let interrupt = Arc::new(Interrupt::new());
    tracing::info!(target: "lurq::render_thread", "the app's windows draw on lurq's render thread");
    std::thread::Builder::new()
      .name("lurq-render".into())
      .spawn({
        #[cfg(windows)]
        let interrupt = interrupt.clone();
        move || {
          run(
            receiver,
            #[cfg(windows)]
            &interrupt,
          )
        }
      })
      .expect("lurq could not start its render thread");
    Service {
      jobs,
      #[cfg(windows)]
      interrupt,
      next_id: std::sync::atomic::AtomicU64::new(1),
    }
  })
}

fn send(job: Job) {
  // The thread ends only by a panic, which every window waiting on it hears of.
  let service = service();
  let _ = service.jobs.send(job);
  #[cfg(windows)]
  service.interrupt.raise();
}

/// The render thread's loop: the engines of every window, each told its jobs in the order they were sent.
///
/// The windows whose frame was presented wait for their swapchain to take the next one when no job is left, all at
/// once ([`wait_for_slots`]). A job that comes meanwhile cuts the wait short, and the windows wait again once the
/// jobs are done.
fn run(receiver: mpsc::Receiver<Job>, #[cfg(windows)] interrupt: &Interrupt) {
  let mut engines: HashMap<u64, Drawn> = HashMap::new();
  let windows: Arc<Mutex<Vec<std::sync::Weak<Window>>>> = Arc::default();
  let mut awaiting: Vec<Awaiting> = Vec::new();
  let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    loop {
      let job = match receiver.try_recv() {
        Ok(job) => job,
        Err(mpsc::TryRecvError::Disconnected) => break,
        Err(mpsc::TryRecvError::Empty) => {
          if !awaiting.is_empty() {
            wait_for_slots(
              &mut engines,
              &mut awaiting,
              #[cfg(windows)]
              interrupt,
            );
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
              transparent: false,
              #[cfg(feature = "perf_profile")]
              profile: None,
            },
          );
        }
        Job::Remove(id) => {
          // Dropped here: a wgpu engine's extensions are shut down on the thread that drew with them.
          awaiting.retain(|awaited| awaited.id != id);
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
        Job::Transparent(id, transparent) => {
          if let Some(drawn) = engines.get_mut(&id) {
            drawn.engine.set_transparent(transparent);
            drawn.transparent = transparent;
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
          {
            // A wait for the slot of the frame before is a wait for this one's now.
            awaiting.retain(|awaited| awaited.id != id);
            awaiting.push(Awaiting {
              id,
              until: Instant::now() + slot_timeout(),
            });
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
    // Before the windows it knows of are told: a window made meanwhile, whose job it never took, reads it here.
    let _ = FAILED.set(message.clone());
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
  /// The window is transparent (`Job::Transparent`).
  transparent: bool,
  /// The context of the pass whose frame comes next (`Job::Profile`, sent before it).
  #[cfg(feature = "perf_profile")]
  profile: Option<crate::app::profiler::ProfileContext>,
}

/// Draws a window's frame; returns whether it was presented, and the window now waits for its swapchain to take
/// the next.
fn draw(drawn: &mut Drawn, frame: Frame) -> bool {
  let Drawn {
    engine,
    window,
    transparent,
    ..
  } = drawn;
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
  let presents_alpha = engine.presents_alpha();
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
    // The tree chose the frame's clear colour by what the engine said before: a transparent window whose surface
    // turns out opaque is drawn again, on its page.
    let opaque_now = std::mem::replace(&mut state.presents_alpha, presents_alpha) != presents_alpha
      && *transparent
      && presents_alpha == Some(false);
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
    let wake = !rendered || wants_redraw || lost || opaque_now;
    state.pending |= wake;
    wake
  };
  window.changed.notify_all();
  if wake {
    (window.waker)();
  }
  rendered
}

/// A window whose frame was presented, waiting for its swapchain to take the next.
struct Awaiting {
  id: u64,
  /// When the wait gives up: a window that cannot be seen may not be taken frames from at all.
  #[cfg_attr(not(windows), allow(dead_code))]
  until: Instant,
}

/// Waits until the swapchain of any window in `awaiting` can take its next frame, or a job comes, and tells the
/// windows whose can that they are ready. A window whose engine cannot tell, or whose wait gave up, is ready at once.
///
/// One wait for all of them: a window is ready when its own display takes its frame, whatever the others' do.
fn wait_for_slots(
  engines: &mut HashMap<u64, Drawn>,
  awaiting: &mut Vec<Awaiting>,
  #[cfg(windows)] interrupt: &Interrupt,
) {
  #[cfg(windows)]
  let now = Instant::now();
  #[cfg(windows)]
  let mut waited: Vec<(u64, std::os::windows::io::RawHandle)> = Vec::new();
  #[cfg(windows)]
  let mut until = now + slot_timeout();
  awaiting.retain(|entry| {
    let Some(drawn) = engines.get_mut(&entry.id) else {
      return false;
    };
    #[cfg(windows)]
    if entry.until > now
      && let Some(waitable) = drawn.engine.frame_slot_waitable()
    {
      // The wait takes the interrupt and as many windows as it can; the others wait in the next.
      if waited.len() < Interrupt::MAX_WAITED {
        waited.push((entry.id, waitable));
        until = until.min(entry.until);
      }
      return true;
    }
    slot_ready(drawn);
    false
  });
  #[cfg(windows)]
  if !waited.is_empty() {
    let handles: Vec<_> = waited.iter().map(|(_, waitable)| *waitable).collect();
    // None: a job came, or a wait gave up (the next call finds which): the jobs first, then the windows again.
    // SAFETY: the waitables are the engines' swapchains' objects, open until an engine is next called, on this
    // thread, after the wait.
    if let Some(index) = unsafe { interrupt.wait_any(&handles, until.saturating_duration_since(now)) } {
      let id = waited[index].0;
      if let Some(drawn) = engines.get_mut(&id) {
        drawn.engine.frame_slot_taken();
        slot_ready(drawn);
      }
      awaiting.retain(|awaited| awaited.id != id);
    }
  }
}

/// Tells a window's tree it is ready for its next frame, waking its loop if it put a frame off.
fn slot_ready(drawn: &Drawn) {
  let wake = {
    let mut state = drawn.window.lock();
    state.awaiting_slot = false;
    std::mem::take(&mut state.deferred)
  };
  drawn.window.changed.notify_all();
  if wake {
    (drawn.window.waker)();
  }
}

/// What cuts the render thread's wait for its windows' displays short: an event every job raises. It stays raised
/// until a wait sees it.
#[cfg(windows)]
struct Interrupt(windows::Win32::Foundation::HANDLE);

// SAFETY: an event is a kernel object, which any thread may set and wait on.
#[cfg(windows)]
unsafe impl Send for Interrupt {}
// SAFETY: as above.
#[cfg(windows)]
unsafe impl Sync for Interrupt {}

#[cfg(windows)]
impl Interrupt {
  /// The windows one wait takes: the system's most objects (`MAXIMUM_WAIT_OBJECTS`, 64), less the interrupt.
  const MAX_WAITED: usize = 64 - 1;

  fn new() -> Self {
    // Auto-reset: the wait that sees it lowers it.
    // SAFETY: no name and no security attributes; the event lives as long as the app.
    let event = unsafe { windows::Win32::System::Threading::CreateEventW(None, false, false, None) }
      .expect("lurq could not make an event for its render thread");
    Self(event)
  }

  fn raise(&self) {
    // SAFETY: the event is open while `self` is.
    unsafe {
      let _ = windows::Win32::System::Threading::SetEvent(self.0);
    }
  }

  /// Waits, for at most `timeout`, until one of `waitables` is signalled, and takes it: its index. None when the
  /// interrupt was raised first, or the time is up. Several signalled: the first is taken, and the interrupt stays
  /// raised.
  ///
  /// # Safety
  ///
  /// The waitables are handles the system can wait on, open until this returns.
  unsafe fn wait_any(&self, waitables: &[std::os::windows::io::RawHandle], timeout: Duration) -> Option<usize> {
    use windows::Win32::{
      Foundation::{HANDLE, WAIT_OBJECT_0},
      System::Threading::WaitForMultipleObjects,
    };
    let handles: Vec<HANDLE> = waitables
      .iter()
      .map(|waitable| HANDLE(*waitable))
      .chain(std::iter::once(self.0))
      .collect();
    // Rounded up: a wait cut to 0 ms before its time would turn the loop until then.
    let millis = u32::try_from(timeout.as_micros().div_ceil(1000)).unwrap_or(u32::MAX - 1);
    // SAFETY: the waitables are open by the caller's word, the event while `self` is.
    let result = unsafe { WaitForMultipleObjects(&handles, false, millis) };
    let index = result.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
    (index < waitables.len()).then_some(index)
  }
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
  /// What the engine was last told of the window's transparency.
  transparent: Option<bool>,
  /// The next frame is the first of a size: it is drawn before the tree goes on.
  sync_next: bool,
  /// No frame was drawn on the window's surface yet: the next waits for it longer ([`FIRST_FRAME_TIMEOUT`]).
  first_frame: bool,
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
      transparent: None,
      sync_next: true,
      first_frame: true,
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
      // Not drawn: the tree asks again once the window is ready, which wakes its loop. A frame put off on the way
      // here (`ready_for_frame`) was already told so; one that came past it (a resize's, an MCP call's) is told
      // here.
      self.window.lock().deferred = true;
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
      let timeout = if std::mem::take(&mut self.first_frame) {
        FIRST_FRAME_TIMEOUT
      } else {
        SYNC_TIMEOUT
      };
      let drawn = self.window.wait(timeout, |state| state.drawn >= given);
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

  fn presents_alpha(&self) -> Option<bool> {
    self.window.lock().presents_alpha
  }

  fn set_transparent(&mut self, transparent: bool) {
    if self.transparent != Some(transparent) {
      self.transparent = Some(transparent);
      send(Job::Transparent(self.id, transparent));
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
    self.first_frame = true;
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
    if state.failed().is_some() {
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
    if let Some(failed) = state.failed() {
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
