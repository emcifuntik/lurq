//! Timers and frame callbacks of a thread rather than of a component: what a binding's runtime runs its language's
//! own on (`lurq_js`'s `setTimeout` and `requestAnimationFrame`), whether or not a component of it is mounted
//! (`lurq::dynamic::thread_timeout`).
//!
//! Every tree of the thread ticks the timers, as it ticks its components': a timer fires once, in the first turn
//! after it is due. The frame callbacks run in the frames of one window of the thread, the first that lives, as its
//! own callbacks do ([`WindowHandle::on_frame`](crate::app::window::WindowHandle::on_frame)). Either wakes the loops
//! of its thread when it is started, from any thread.

use std::{
  cell::RefCell,
  sync::{
    Arc, OnceLock, Weak,
    atomic::{AtomicU64, Ordering},
  },
  thread::ThreadId,
};

use parking_lot::{Mutex, MutexGuard};

use super::{
  Timeout, Timer, TimerInner,
  frames::{Frame, FrameCallback, WindowFrames},
};
use crate::{
  app::window::WindowWaker,
  time::{Duration, Instant},
};

thread_local! {
  /// The thread's timers, while their handles live.
  static TIMERS: RefCell<Vec<Weak<Mutex<TimerInner>>>> = const { RefCell::new(Vec::new()) };
  static FRAMES: WindowFrames = WindowFrames::default();
}

/// The loops of every thread's trees, in the order they were noted, each with its key.
fn loops() -> MutexGuard<'static, Vec<(ThreadId, u64, WindowWaker)>> {
  static LOOPS: OnceLock<Mutex<Vec<(ThreadId, u64, WindowWaker)>>> = OnceLock::new();
  LOOPS.get_or_init(Mutex::default).lock()
}

/// A tree's loop, noted as one of its thread's: woken for the thread's timers and frames while it lives.
pub(crate) struct ThreadLoop(u64);

impl Drop for ThreadLoop {
  fn drop(&mut self) {
    loops().retain(|(_, key, _)| *key != self.0);
  }
}

impl ThreadLoop {
  /// Notes `wake` as a loop of this thread.
  pub(crate) fn note(wake: WindowWaker) -> Self {
    static KEYS: AtomicU64 = AtomicU64::new(0);
    let key = KEYS.fetch_add(1, Ordering::Relaxed);
    loops().push((std::thread::current().id(), key, wake));
    Self(key)
  }
}

/// Whether the tree whose loop is `noted` runs the thread's frame callbacks: the first noted loop of the thread that
/// lives, or a tree not noted yet where the thread has none.
pub(crate) fn leads(noted: Option<&ThreadLoop>) -> bool {
  let thread = std::thread::current().id();
  let first = loops()
    .iter()
    .find(|(owner, ..)| *owner == thread)
    .map(|(_, key, _)| *key);
  match (noted, first) {
    (Some(noted), Some(first)) => noted.0 == first,
    (None, None) => true,
    _ => false,
  }
}

/// Wakes the loops of `thread`, outside the lock: a waker may take other locks.
fn wake_loops(thread: ThreadId) {
  let wakers: Vec<WindowWaker> = loops()
    .iter()
    .filter(|(owner, ..)| *owner == thread)
    .map(|(_, _, wake)| wake.clone())
    .collect();
  for wake in wakers {
    wake();
  }
}

/// What wakes the loops of this thread, from any thread.
fn waker() -> WindowWaker {
  let thread = std::thread::current().id();
  Arc::new(move || wake_loops(thread))
}

#[cfg_attr(not(feature = "dynamic"), allow(dead_code))]
pub(crate) fn timeout(f: impl Fn() + Send + Sync + 'static) -> Timeout {
  let timer = Timer::new(Duration::ZERO, false, f, Some(waker()));
  TIMERS.with(|timers| timers.borrow_mut().push(Arc::downgrade(&timer.inner)));
  Timeout { timer }
}

#[cfg_attr(not(feature = "dynamic"), allow(dead_code))]
pub(crate) fn frame(callback: impl FnMut(Frame) -> bool + Send + 'static) -> FrameCallback {
  let made = FRAMES.with(|frames| frames.add(Box::new(callback), Some(waker())));
  // A callback added outside a turn of the loop is run from its next one.
  wake_loops(std::thread::current().id());
  made
}

/// The thread's timers whose handles live, taken out of the list: a callback may make another.
fn timers() -> Vec<Timer> {
  TIMERS.with(|timers| {
    let mut timers = timers.borrow_mut();
    timers.retain(|timer| timer.strong_count() > 0);
    timers
      .iter()
      .filter_map(Weak::upgrade)
      .map(|inner| Timer { inner })
      .collect()
  })
}

/// Fires the timers due at `now`: whether any fired.
pub(crate) fn tick_timers(now: Instant) -> bool {
  let mut fired = false;
  for timer in timers() {
    fired |= timer.tick(now);
  }
  fired
}

pub(crate) fn next_timer_fire() -> Option<Instant> {
  timers().iter().filter_map(Timer::next_fire).min()
}

pub(crate) fn has_active_timers() -> bool {
  timers().iter().any(Timer::is_active)
}

pub(crate) fn has_active_frames() -> bool {
  FRAMES.with(WindowFrames::any_active)
}

/// Runs the frame callbacks for the frame at `now`: whether any ran.
pub(crate) fn run_frames(now: Instant) -> bool {
  FRAMES.with(Clone::clone).run(now)
}

pub(crate) fn forget_last_frames() {
  FRAMES.with(WindowFrames::forget_last);
}
