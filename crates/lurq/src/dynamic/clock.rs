//! Time for a binding's own timers and frames: what the timers of its language (`setTimeout`,
//! `requestAnimationFrame`) run on. They are the thread's, not a component's: they run whether or not a component of
//! the binding is mounted.

use std::time::Duration;

use crate::{
  app::ctx::{Frame, FrameCallback, Timeout, thread_work},
  time::Instant,
};

/// Now, as lurq's timers count it: the clock a test drives ([`Tree::set_timer_clock`](crate::app::Tree::set_timer_clock))
/// or the wall clock.
pub fn timer_now() -> Instant {
  crate::app::ctx::timer_now()
}

/// Has `timeout` fire `after` from now, whatever it was to fire at before. It can be called from any thread: it wakes
/// the loop that runs it.
pub fn arm(timeout: &Timeout, after: Duration) {
  timeout.set_duration(after);
  timeout.restart();
}

/// A timeout of this thread rather than of a component, stopped until it is armed ([`arm`]): every tree of the
/// thread ticks it, and it fires once, in the first turn after it is due. Started or armed from another thread, it
/// wakes this thread's loops. It lives as long as its handle (and its clones) do.
pub fn thread_timeout(f: impl Fn() + Send + Sync + 'static) -> Timeout {
  thread_work::timeout(f)
}

/// A frame callback of this thread rather than of a component: it runs once in each frame the first living window of
/// the thread draws, for as long as it returns `true`, as
/// [`WindowHandle::on_frame`](crate::app::window::WindowHandle::on_frame)'s do. Running at once; once it stops,
/// [`FrameCallback::start`] starts it again, from any thread.
pub fn thread_frame(callback: impl FnMut(Frame) -> bool + Send + 'static) -> FrameCallback {
  thread_work::frame(callback)
}
