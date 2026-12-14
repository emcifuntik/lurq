//! Time for a binding's own timers: what the timers of its language (`setTimeout`) are driven by, through a timer of
//! one of its components.

use std::time::Duration;

use crate::{app::ctx::Timeout, time::Instant};

/// Now, as lurq's timers count it: the clock a test drives ([`Tree::set_timer_clock`](crate::app::Tree::set_timer_clock))
/// or the wall clock.
pub fn timer_now() -> Instant {
  crate::app::ctx::timer_now()
}

/// Has `timeout` fire `after` from now, whatever it was to fire at before. It can be called from any thread: it wakes
/// the window's loop.
pub fn arm(timeout: &Timeout, after: Duration) {
  timeout.set_duration(after);
  timeout.restart();
}
