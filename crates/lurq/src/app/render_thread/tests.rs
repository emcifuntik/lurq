//! A window's engine on the render thread: frames are drawn there, in order, one at a time, while the tree goes
//! on; a frame of a new size is drawn before the tree goes on; what the engine says comes back to the tree.
use std::{
  sync::{Arc, Condvar, Mutex},
  time::Duration,
};

use raw_window_handle::{DisplayHandle, HasDisplayHandle, HasWindowHandle, WindowHandle};

use crate::{
  app::{App, render_engine::RenderEngine, runtime::Tree},
  components::Text,
  layout::render_list::RenderList,
};

/// A surface with a window handle, so a pass renders; the engines here never use it.
struct Surface;

impl HasWindowHandle for Surface {
  fn window_handle(&self) -> Result<WindowHandle<'_>, raw_window_handle::HandleError> {
    let handle = raw_window_handle::Win32WindowHandle::new(std::num::NonZeroIsize::new(1).unwrap());
    // SAFETY: never dereferenced: the test engines ignore it.
    Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
  }
}

impl HasDisplayHandle for Surface {
  fn display_handle(&self) -> Result<DisplayHandle<'_>, raw_window_handle::HandleError> {
    // SAFETY: as above.
    Ok(unsafe { DisplayHandle::borrow_raw(raw_window_handle::WindowsDisplayHandle::new().into()) })
  }
}

/// What a test's engines did, and what the test lets them do.
#[derive(Default)]
struct Told {
  /// Each frame drawn: the thread that drew it and the size the engine was told.
  drawn: Vec<(String, (u32, u32))>,
  made: usize,
  dropped: Vec<String>,
  /// The frames still to be drawn as failed (`render` returns false).
  fail: usize,
  /// Whether the engine says it is lost after its next frame.
  lose: bool,
  /// While set, a frame waits before it is drawn.
  hold: bool,
  /// How many times the display took a frame (the render thread saw the engine's waitable signalled).
  slot_waits: usize,
  /// What the engine was told of the window's transparency, and on which thread.
  transparent: Option<(bool, String)>,
  /// Whether the engine's surface takes alpha, once it has drawn a frame.
  alpha: bool,
  /// The threads the frames were presented on whose present the engine left.
  #[cfg(all(target_os = "macos", feature = "wgpu"))]
  presented: Vec<String>,
}

#[derive(Clone, Default)]
struct Shared(Arc<(Mutex<Told>, Condvar)>, Arc<Display>);

/// The engines' frame latency object: an event the test holds (unsignalled) or lets go of (signalled: the display
/// takes every frame at once).
struct Display {
  #[cfg(windows)]
  event: windows::Win32::Foundation::HANDLE,
}

// SAFETY: an event, which any thread may set and wait on.
unsafe impl Send for Display {}
// SAFETY: as above.
unsafe impl Sync for Display {}

impl Default for Display {
  fn default() -> Self {
    Self {
      // Manual-reset, signalled.
      // SAFETY: no name and no security attributes; closed on drop.
      #[cfg(windows)]
      event: unsafe { windows::Win32::System::Threading::CreateEventW(None, true, true, None) }.unwrap(),
    }
  }
}

#[cfg(windows)]
impl Drop for Display {
  fn drop(&mut self) {
    // SAFETY: made in `default`, closed once, after every engine that waited on it is gone with the `Shared`.
    unsafe {
      let _ = windows::Win32::Foundation::CloseHandle(self.event);
    }
  }
}

/// How long the render thread waits for a display a test holds (`slot_timeout`); the test of that timeout sets its
/// own.
static SLOT_TIMEOUT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(60_000);

pub(super) fn slot_timeout() -> Option<Duration> {
  Some(Duration::from_millis(
    SLOT_TIMEOUT_MS.load(std::sync::atomic::Ordering::SeqCst),
  ))
}

impl Shared {
  /// Holds the display (it takes no frame) or lets it go.
  #[cfg(windows)]
  fn hold_slot(&self, hold: bool) {
    use windows::Win32::System::Threading::{ResetEvent, SetEvent};
    // SAFETY: the event is open while the `Shared` is.
    unsafe {
      let _ = if hold {
        ResetEvent(self.1.event)
      } else {
        SetEvent(self.1.event)
      };
    }
  }

  fn with<R>(&self, f: impl FnOnce(&mut Told) -> R) -> R {
    let result = f(&mut self.0.0.lock().unwrap());
    self.0.1.notify_all();
    result
  }

  fn drawn(&self) -> usize {
    self.with(|told| told.drawn.len())
  }
}

#[cfg(all(target_os = "macos", feature = "wgpu"))]
thread_local! {
  static SHOWN: std::cell::Cell<Option<crate::app::window_layer::Shown>> = const { std::cell::Cell::new(None) };
}

/// How this test's frames are shown, where it says.
#[cfg(all(target_os = "macos", feature = "wgpu"))]
pub(super) fn shown() -> Option<crate::app::window_layer::Shown> {
  SHOWN.get()
}

struct Engine {
  shared: Shared,
  /// The next frame's present is left, and the one that was.
  #[cfg(all(target_os = "macos", feature = "wgpu"))]
  left: (bool, bool),
  size: (u32, u32),
  lost: bool,
  /// Left in the place of one taken to the render thread: never used.
  taken: bool,
}

impl Drop for Engine {
  fn drop(&mut self) {
    if self.taken {
      return;
    }
    let thread = current_thread();
    self.shared.with(|told| told.dropped.push(thread));
  }
}

fn current_thread() -> String {
  std::thread::current().name().unwrap_or("?").to_owned()
}

impl RenderEngine for Engine {
  fn take_send(&mut self) -> Option<Box<dyn RenderEngine + Send>> {
    self.taken = true;
    Some(Box::new(Engine {
      shared: self.shared.clone(),
      #[cfg(all(target_os = "macos", feature = "wgpu"))]
      left: (false, false),
      size: self.size,
      lost: self.lost,
      taken: false,
    }))
  }

  fn resize(&mut self, width: u32, height: u32) {
    self.size = (width, height);
  }

  fn set_transparent(&mut self, transparent: bool) {
    let thread = current_thread();
    self.shared.with(|told| told.transparent = Some((transparent, thread)));
  }

  fn presents_alpha(&self) -> Option<bool> {
    // The surface is made with the first frame.
    self.shared.with(|told| (!told.drawn.is_empty()).then_some(told.alpha))
  }

  #[cfg(all(target_os = "macos", feature = "wgpu"))]
  fn leave_present(&mut self) {
    self.left.0 = true;
  }

  #[cfg(all(target_os = "macos", feature = "wgpu"))]
  fn take_present(&mut self) -> Option<Box<dyn FnOnce() + Send>> {
    let shared = self.shared.clone();
    std::mem::take(&mut self.left.1).then(|| -> Box<dyn FnOnce() + Send> {
      Box::new(move || shared.with(|told| told.presented.push(current_thread())))
    })
  }

  fn render(&mut self, _list: &RenderList, _window: WindowHandle<'_>, _display: DisplayHandle<'_>) -> bool {
    let (lock, changed) = &*self.shared.0;
    let mut told = changed.wait_while(lock.lock().unwrap(), |told| told.hold).unwrap();
    if told.lose {
      self.lost = true;
    }
    if told.fail > 0 {
      told.fail -= 1;
      return false;
    }
    told.drawn.push((current_thread(), self.size));
    #[cfg(all(target_os = "macos", feature = "wgpu"))]
    {
      self.left = (false, self.left.0);
    }
    true
  }

  #[cfg(windows)]
  fn frame_slot_waitable(&self) -> Option<std::os::windows::io::RawHandle> {
    Some(self.shared.1.event.0)
  }

  fn frame_slot_taken(&mut self) {
    self.shared.with(|told| told.slot_waits += 1);
  }

  fn lost(&self) -> bool {
    self.lost
  }
}

/// Waits until `done` holds of what the engines did, for at most five seconds.
fn wait_until(shared: &Shared, done: impl Fn(&Told) -> bool) {
  let (lock, changed) = &*shared.0;
  let (told, _) = changed
    .wait_timeout_while(lock.lock().unwrap(), Duration::from_secs(5), |told| !done(told))
    .unwrap();
  assert!(done(&told), "the render thread did not get there in time");
}

/// Counts the wakes of the window's loop.
fn count_wakes(tree: &Tree) -> Arc<std::sync::atomic::AtomicUsize> {
  let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
  tree.window().attach_shell(Arc::new({
    let wakes = wakes.clone();
    move || {
      wakes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
  }));
  wakes
}

/// The tests share the app's one render thread, and a frame one of them holds holds the others': they run one at
/// a time.
fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
  static ONE: Mutex<()> = Mutex::new(());
  ONE.lock().unwrap_or_else(|error| error.into_inner())
}

fn tree(shared: &Shared) -> (Tree, App) {
  let mut tree = Tree::new();
  tree.set_render_thread(true);
  tree.set_render_engine_factory({
    let shared = shared.clone();
    move || {
      shared.with(|told| told.made += 1);
      Box::new(Engine {
        shared: shared.clone(),
        #[cfg(all(target_os = "macos", feature = "wgpu"))]
        left: (false, false),
        size: (0, 0),
        lost: false,
        taken: false,
      })
    }
  });
  tree.resize(300, 120);
  tree.set_root(Text::new("abc"));
  (tree, App::new())
}

fn finish(tree: &mut Tree) {
  assert!(tree.finish_render_frames(Duration::from_secs(5)));
}

#[test]
fn frames_are_drawn_on_the_render_thread_in_order() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  assert!(tree.pass(&mut app, &Surface).rendered);
  tree.resize(320, 140);
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  let drawn = shared.with(|told| told.drawn.clone());
  assert_eq!(
    drawn,
    [
      ("lurq-render".to_owned(), (300, 120)),
      ("lurq-render".to_owned(), (320, 140))
    ]
  );
}

#[test]
fn the_tree_goes_on_while_its_frame_is_drawn() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  // The first frame of a size is drawn before the pass returns.
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(shared.drawn(), 1);

  // The next is handed over and the pass returns while the engine holds it.
  shared.with(|told| told.hold = true);
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(shared.drawn(), 1, "the pass did not wait for the frame");

  // One frame at a time: the one after waits for it, and is not drawn while it is held.
  tree.request_redraw();
  let report = tree.pass(&mut app, &Surface);
  assert!(
    !report.rendered,
    "a frame handed over while the one before is held is not drawn"
  );
  assert!(tree.needs_redraw(), "and the tree asks for it again");

  shared.with(|told| told.hold = false);
  finish(&mut tree);
  assert_eq!(shared.drawn(), 2);
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(shared.drawn(), 3);
}

#[test]
fn a_frame_of_a_new_size_is_drawn_before_the_pass_returns() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  assert!(tree.pass(&mut app, &Surface).rendered);
  // A slow frame of a new size: the pass waits for it.
  let release = {
    let shared = shared.clone();
    shared.with(|told| told.hold = true);
    std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(30));
      shared.with(|told| told.hold = false);
    })
  };
  tree.resize(400, 200);
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(
    shared.with(|told| told.drawn.last().cloned()),
    Some(("lurq-render".to_owned(), (400, 200)))
  );
  release.join().unwrap();
}

#[test]
fn a_frame_the_engine_could_not_draw_is_asked_for_again() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  assert!(tree.pass(&mut app, &Surface).rendered);
  shared.with(|told| told.fail = 1);
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered, "handed over");
  finish(&mut tree);
  assert_eq!(shared.drawn(), 1, "the engine did not draw it");
  assert!(tree.needs_redraw(), "the tree asks for the frame again");
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(shared.drawn(), 2);
  assert!(!tree.needs_redraw());
}

#[test]
fn a_lost_engine_is_let_go_of_on_the_render_thread_and_made_again() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  assert!(tree.pass(&mut app, &Surface).rendered);
  shared.with(|told| told.lose = true);
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  shared.with(|told| told.lose = false);
  assert!(tree.needs_redraw(), "a lost engine asks for the next frame");
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  let (made, dropped) = shared.with(|told| (told.made, told.dropped.clone()));
  assert_eq!(made, 2, "another engine is made in its place");
  assert_eq!(dropped, ["lurq-render"], "the lost one is let go of where it drew");
  assert_eq!(
    shared.with(|told| told.drawn.last().cloned()),
    Some(("lurq-render".to_owned(), (300, 120)))
  );
}

#[test]
fn an_engine_that_cannot_be_sent_draws_on_the_ui_thread() {
  let _one = one_at_a_time();
  struct Here(std::rc::Rc<std::cell::RefCell<Vec<String>>>);
  impl RenderEngine for Here {
    fn resize(&mut self, _width: u32, _height: u32) {}
    fn render(&mut self, _list: &RenderList, _window: WindowHandle<'_>, _display: DisplayHandle<'_>) -> bool {
      self.0.borrow_mut().push(current_thread());
      true
    }
  }
  let drawn = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
  let mut tree = Tree::new();
  tree.set_render_thread(true);
  tree.set_render_engine_factory({
    let drawn = drawn.clone();
    move || Box::new(Here(drawn.clone()))
  });
  tree.resize(100, 100);
  tree.set_root(Text::new("abc"));
  assert!(tree.pass(&mut App::new(), &Surface).rendered);
  assert_eq!(*drawn.borrow(), [current_thread()]);
}

#[test]
fn turning_the_render_thread_on_moves_the_engine_there() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let mut tree = Tree::new();
  tree.set_render_engine_factory({
    let shared = shared.clone();
    move || {
      shared.with(|told| told.made += 1);
      Box::new(Engine {
        shared: shared.clone(),
        #[cfg(all(target_os = "macos", feature = "wgpu"))]
        left: (false, false),
        size: (0, 0),
        lost: false,
        taken: false,
      })
    }
  });
  tree.resize(300, 120);
  tree.set_root(Text::new("abc"));
  let mut app = App::new();
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(shared.with(|told| told.drawn[0].0.clone()), current_thread());

  tree.set_render_thread(true);
  assert!(
    tree.needs_redraw(),
    "the window is drawn again by the engine made for the render thread"
  );
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(
    shared.with(|told| told.drawn.last().cloned()),
    Some(("lurq-render".to_owned(), (300, 120)))
  );
  assert_eq!(shared.with(|told| told.made), 2);
}

/// A display to wait for is a frame latency object, which only Windows has.
#[cfg(windows)]
#[test]
fn a_frame_is_put_off_until_the_display_can_take_it() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  let wakes = count_wakes(&tree);
  shared.hold_slot(true);
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(shared.drawn(), 1);

  // Presented, and the display has not taken it: a frame built now would wait for it.
  tree.request_redraw();
  assert!(!tree.ready_for_frame());
  assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 0);

  // The display takes it: the window is ready, and its loop is woken for the frame it put off.
  shared.hold_slot(false);
  wait_until(&shared, |told| told.slot_waits == 1);
  finish(&mut tree);
  let woken = std::time::Instant::now();
  while wakes.load(std::sync::atomic::Ordering::SeqCst) == 0 {
    assert!(woken.elapsed() < Duration::from_secs(5), "the loop was not woken");
    std::thread::yield_now();
  }
  assert!(tree.ready_for_frame());
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(shared.drawn(), 2);
}

/// A display to wait for is a frame latency object, which only Windows has.
#[cfg(windows)]
#[test]
fn a_window_that_put_no_frame_off_is_not_woken() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  let wakes = count_wakes(&tree);
  assert!(tree.pass(&mut app, &Surface).rendered);
  wait_until(&shared, |told| told.slot_waits == 1);
  // The window's side is told just after the engine waited.
  let ready = std::time::Instant::now();
  while !tree.ready_for_frame() {
    assert!(
      ready.elapsed() < Duration::from_secs(5),
      "the window did not become ready"
    );
    std::thread::yield_now();
  }
  assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 0);
}

/// A display to wait for is a frame latency object, which only Windows has.
#[cfg(windows)]
#[test]
fn the_first_frame_of_a_size_is_not_put_off() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  shared.hold_slot(true);
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert!(!tree.ready_for_frame());
  tree.resize(320, 140);
  assert!(
    tree.ready_for_frame(),
    "Windows stretches the last frame until one of the new size comes"
  );
  shared.hold_slot(false);
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(shared.with(|told| told.drawn.last().unwrap().1), (320, 140));
}

/// A display to wait for is a frame latency object, which only Windows has.
#[cfg(windows)]
#[test]
fn a_frame_that_was_not_presented_does_not_wait_for_the_display() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  assert!(tree.pass(&mut app, &Surface).rendered);
  wait_until(&shared, |told| told.slot_waits == 1);
  shared.with(|told| told.fail = 1);
  tree.request_redraw();
  let _ = tree.pass(&mut app, &Surface);
  finish(&mut tree);
  // Nothing was presented for the display to take.
  assert!(tree.ready_for_frame());
  assert_eq!(shared.with(|told| told.slot_waits), 1);
}

/// A display to wait for is a frame latency object, which only Windows has.
#[cfg(windows)]
#[test]
fn a_window_waiting_for_its_display_does_not_hold_up_another() {
  let _one = one_at_a_time();
  let (held, other) = (Shared::default(), Shared::default());
  let (mut held_tree, mut held_app) = tree(&held);
  let (mut other_tree, mut other_app) = tree(&other);
  let wakes = count_wakes(&held_tree);

  // The first window's display does not take its frame: the render thread waits for it.
  held.hold_slot(true);
  assert!(held_tree.pass(&mut held_app, &Surface).rendered);
  finish(&mut held_tree);
  held_tree.request_redraw();
  assert!(!held_tree.ready_for_frame());

  // A frame of the other window is drawn meanwhile, not after the first's wait.
  let started = std::time::Instant::now();
  assert!(other_tree.pass(&mut other_app, &Surface).rendered);
  finish(&mut other_tree);
  assert!(started.elapsed() < Duration::from_secs(1));
  assert_eq!(other.drawn(), 1);

  // Its display takes it while the first's does not: it is ready, the first is not.
  wait_until(&other, |told| told.slot_waits == 1);
  let ready = std::time::Instant::now();
  while !other_tree.ready_for_frame() {
    assert!(
      ready.elapsed() < Duration::from_secs(5),
      "the other window did not become ready"
    );
    std::thread::yield_now();
  }
  assert!(!held_tree.ready_for_frame());
  assert_eq!(held.with(|told| told.slot_waits), 0);

  // The first window is woken when its display takes the frame.
  held.hold_slot(false);
  wait_until(&held, |told| told.slot_waits == 1);
  let woken = std::time::Instant::now();
  while wakes.load(std::sync::atomic::Ordering::SeqCst) == 0 {
    assert!(woken.elapsed() < Duration::from_secs(5), "the loop was not woken");
    std::thread::yield_now();
  }
  assert!(held_tree.ready_for_frame());
}

/// A display to wait for is a frame latency object, which only Windows has.
#[cfg(windows)]
#[test]
fn a_display_that_does_not_take_the_frame_is_given_up_on() {
  let _one = one_at_a_time();
  SLOT_TIMEOUT_MS.store(50, std::sync::atomic::Ordering::SeqCst);
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  shared.hold_slot(true);
  let started = std::time::Instant::now();
  assert!(tree.pass(&mut app, &Surface).rendered);
  while !tree.ready_for_frame() {
    assert!(
      started.elapsed() < Duration::from_secs(5),
      "the wait was not given up on"
    );
    std::thread::yield_now();
  }
  SLOT_TIMEOUT_MS.store(60_000, std::sync::atomic::Ordering::SeqCst);
  assert!(started.elapsed() >= Duration::from_millis(50));
  // Not taken: the next frame's acquire waits for the display itself.
  assert_eq!(shared.with(|told| told.slot_waits), 0);
  shared.hold_slot(false);
}

/// A display to wait for is a frame latency object, which only Windows has.
#[cfg(windows)]
#[test]
fn a_frame_not_handed_over_in_time_is_asked_for_when_the_one_before_is_drawn() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  let wakes = count_wakes(&tree);
  assert!(tree.pass(&mut app, &Surface).rendered);
  wait_until(&shared, |told| told.slot_waits == 1);

  // A frame is handed over and takes long to draw.
  shared.with(|told| told.hold = true);
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered);
  // A resize's frame comes past the window's readiness, and the one before is not drawn in time.
  tree.resize(320, 140);
  assert!(!tree.pass(&mut app, &Surface).rendered);
  assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 0);

  // Once the frame before is drawn and its display takes it, the loop is woken to ask again.
  shared.with(|told| told.hold = false);
  let woken = std::time::Instant::now();
  while wakes.load(std::sync::atomic::Ordering::SeqCst) == 0 {
    assert!(woken.elapsed() < Duration::from_secs(5), "the loop was not woken");
    std::thread::yield_now();
  }
  assert!(tree.ready_for_frame());
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(shared.with(|told| told.drawn.last().unwrap().1), (320, 140));
}

#[test]
fn a_transparent_window_s_engine_on_the_render_thread_is_told_it_is() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  tree.window().set_transparent(true);
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(
    shared.with(|told| told.transparent.clone()),
    Some((true, "lurq-render".to_owned()))
  );
  // Its surface takes no alpha: the tree hears of it and draws the window again, on its page.
  assert!(!tree.clears_transparent());
  assert!(tree.needs_redraw());
}

#[test]
fn a_surface_with_alpha_is_told_to_the_tree_after_its_first_frame() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  shared.with(|told| told.alpha = true);
  let (mut tree, mut app) = tree(&shared);
  tree.window().set_transparent(true);
  assert!(tree.clears_transparent(), "no surface yet: cleared to nothing");
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert!(tree.clears_transparent());
  assert!(!tree.needs_redraw());
}

#[test]
fn a_window_whose_build_gives_it_an_engine_draws_on_the_render_thread_too() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let own = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  app.window_opener().open("Its own engine", 200, 100, {
    let own = own.clone();
    move |_, tree| {
      // Made before the window hears where it draws.
      tree.set_render_engine_factory(move || {
        Box::new(Engine {
          shared: own.clone(),
          #[cfg(all(target_os = "macos", feature = "wgpu"))]
          left: (false, false),
          size: (0, 0),
          lost: false,
          taken: false,
        })
      });
      tree.set_root(Text::new("abc"));
    }
  });
  assert!(tree.apply_secondary_window_requests(&mut app));
  let window = tree.secondary_window_mut(0).unwrap().tree_mut();
  window.resize(200, 100);
  assert!(window.pass(&mut app, &Surface).rendered);
  finish(window);
  assert_eq!(
    own.with(|told| told.drawn.clone()),
    [("lurq-render".to_owned(), (200, 100))]
  );
}

/// A window whose display's refreshes are listened to, which the tests tell themselves: `macos::DisplayLink` needs a
/// view and the main thread.
#[cfg(target_os = "macos")]
fn paced_tree(shared: &Shared) -> (Tree, App, Arc<super::Window>) {
  let mut tree = Tree::new();
  let made: std::rc::Rc<std::cell::RefCell<Option<Arc<super::Window>>>> = Default::default();
  let waker = tree.window().loop_waker();
  tree.set_render_engine_factory({
    let (shared, made) = (shared.clone(), made.clone());
    move || {
      let engine = super::ThreadedEngine::new(
        Box::new(Engine {
          shared: shared.clone(),
          #[cfg(all(target_os = "macos", feature = "wgpu"))]
          left: (false, false),
          size: (0, 0),
          lost: false,
          taken: false,
        }),
        waker.clone(),
      );
      engine.window.lock().paced = true;
      *made.borrow_mut() = Some(engine.window.clone());
      Box::new(engine)
    }
  });
  tree.resize(300, 120);
  tree.set_root(Text::new("abc"));
  let window = made.borrow_mut().take().unwrap();
  (tree, App::new(), window)
}

#[cfg(target_os = "macos")]
#[test]
fn a_frame_is_put_off_until_the_display_refreshes() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app, window) = paced_tree(&shared);
  let wakes = count_wakes(&tree);
  let woken = || wakes.load(std::sync::atomic::Ordering::SeqCst);
  assert!(tree.pass(&mut app, &Surface).rendered);

  // A refresh while a frame is drawn is not the one that takes it.
  shared.with(|told| told.hold = true);
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert!(!tree.ready_for_frame());
  window.slot_ready();
  assert!(!tree.ready_for_frame());
  shared.with(|told| told.hold = false);
  finish(&mut tree);
  assert!(!tree.ready_for_frame(), "presented, and not taken yet");
  assert_eq!(woken(), 0);

  window.slot_ready();
  assert_eq!(woken(), 1, "the loop is woken for the frame it put off");
  assert!(tree.ready_for_frame());

  // A window that put no frame off is not woken at each refresh.
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  window.slot_ready();
  window.slot_ready();
  assert_eq!(woken(), 1);
  assert_eq!(shared.drawn(), 3);
}

#[cfg(target_os = "macos")]
#[test]
fn a_window_that_cannot_be_drawn_to_is_tried_again_at_a_refresh() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app, window) = paced_tree(&shared);
  let wakes = count_wakes(&tree);
  let woken = || wakes.load(std::sync::atomic::Ordering::SeqCst);
  assert!(tree.pass(&mut app, &Surface).rendered);
  window.slot_ready();

  // Hidden or minimized: the layer gives nothing to draw to. Woken at once, the loop would turn as fast as it can.
  shared.with(|told| told.fail = 1);
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered, "handed over");
  finish(&mut tree);
  assert!(tree.needs_redraw());
  assert!(!tree.ready_for_frame());
  assert_eq!(woken(), 0);

  window.slot_ready();
  assert_eq!(woken(), 1, "and it is woken with no one having asked");
  assert!(tree.ready_for_frame());
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!(shared.drawn(), 2);
}

#[cfg(target_os = "macos")]
#[test]
fn a_window_no_refresh_comes_for_is_ready_in_time() {
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app, _window) = paced_tree(&shared);
  let wakes = count_wakes(&tree);
  SLOT_TIMEOUT_MS.store(50, std::sync::atomic::Ordering::SeqCst);
  let presented = std::time::Instant::now();
  assert!(tree.pass(&mut app, &Surface).rendered);
  SLOT_TIMEOUT_MS.store(60_000, std::sync::atomic::Ordering::SeqCst);
  assert!(!tree.ready_for_frame());
  while wakes.load(std::sync::atomic::Ordering::SeqCst) == 0 {
    assert!(presented.elapsed() < Duration::from_secs(5), "the loop was not woken");
    std::thread::yield_now();
  }
  assert!(
    presented.elapsed() >= Duration::from_millis(45),
    "it waited for the display"
  );
  assert!(tree.ready_for_frame());
}

#[cfg(target_os = "macos")]
#[test]
fn the_render_thread_is_scheduled_as_the_main_thread_is() {
  unsafe extern "C" {
    fn qos_class_self() -> u32;
  }
  let class = std::thread::spawn(|| {
    super::macos::work_as_the_ui_does();
    // SAFETY: reads this thread's own class.
    unsafe { qos_class_self() }
  });
  assert_eq!(class.join().unwrap(), 0x21, "user interactive");
}

/// Core Animation shows a frame with the window's size only in the transaction that gives it, which is the main
/// thread's: the frame is drawn on the render thread and presented where it is waited for.
#[cfg(all(target_os = "macos", feature = "wgpu"))]
#[test]
fn the_ui_thread_presents_a_frame_of_a_new_size() {
  use crate::app::window_layer::Shown;
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  let presented = || shared.with(|told| told.presented.clone());
  SHOWN.set(Some(Shown::WithTheWindow));
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(
    presented(),
    Vec::<String>::new(),
    "a window's first frame is presented by itself"
  );

  tree.resize(400, 160);
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(presented(), [current_thread()]);
  assert_eq!(
    shared.with(|told| told.drawn.last().cloned()),
    Some(("lurq-render".to_owned(), (400, 160)))
  );

  // The next one is of the same size, and is not waited for.
  SHOWN.set(Some(Shown::Apart));
  tree.request_redraw();
  assert!(tree.pass(&mut app, &Surface).rendered);
  finish(&mut tree);
  assert_eq!((shared.drawn(), presented().len()), (3, 1));
}

#[cfg(all(target_os = "macos", feature = "wgpu"))]
#[test]
fn a_frame_the_ui_thread_did_not_wait_for_is_presented_where_it_is_drawn() {
  use crate::app::window_layer::Shown;
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  assert!(tree.pass(&mut app, &Surface).rendered);
  SHOWN.set(Some(Shown::WithTheWindow));
  shared.with(|told| told.hold = true);
  tree.resize(400, 160);
  assert!(tree.pass(&mut app, &Surface).rendered, "handed over, and given up on");
  assert!(shared.with(|told| told.presented.is_empty()));
  shared.with(|told| told.hold = false);
  finish(&mut tree);
  let drawn = std::time::Instant::now();
  while shared.with(|told| told.presented.is_empty()) {
    assert!(drawn.elapsed() < Duration::from_secs(5), "the frame was not presented");
    std::thread::yield_now();
  }
  assert_eq!(shared.with(|told| told.presented.clone()), ["lurq-render"]);
}

/// A second frame in one transaction is not shown when it ends: the window would stay with the first, of a size it
/// no longer has.
#[cfg(all(target_os = "macos", feature = "wgpu"))]
#[test]
fn a_second_size_in_one_transaction_is_drawn_after_it() {
  use crate::app::window_layer::Shown;
  let _one = one_at_a_time();
  let shared = Shared::default();
  let (mut tree, mut app) = tree(&shared);
  assert!(tree.pass(&mut app, &Surface).rendered);
  SHOWN.set(Some(Shown::Later));
  tree.resize(400, 160);
  assert!(!tree.pass(&mut app, &Surface).rendered);
  assert_eq!(shared.drawn(), 1);
  assert!(tree.needs_redraw(), "the frame is asked for again");

  SHOWN.set(Some(Shown::Apart));
  assert!(tree.pass(&mut app, &Surface).rendered);
  assert_eq!(
    shared.with(|told| told.drawn.last().cloned()),
    Some(("lurq-render".to_owned(), (400, 160)))
  );
  assert!(shared.with(|told| told.presented.is_empty()));
}
