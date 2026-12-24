//! Where a window's frames come from: the one place the shell asks for a frame, learns that one is due and says
//! that one was shown, whatever paces them on the platform.
//!
//! - On a desktop a frame is a redraw winit is asked for, and the frames that come from time (an animation's, a
//!   transition's) are held to the display's refresh by [`FramePacing`].
//! - On iOS a `CADisplayLink` fires once a refresh while frames are wanted and for a moment after, and the shell
//!   presents from the turn of the loop it wakes. It is the only clock: a frame from time is asked for as soon as the
//!   timeline changes and waits for the next refresh like any other, with no pacing of the shell's own on top, which
//!   went by a refresh rate the monitor reports as 60 Hz on a display that runs at 120.

use winit::{event::WindowEvent, window::Window};

use super::frame_pacing::{FramePacing, PresentedFrame, next_change};
use crate::{app::Tree, time::Instant};

/// The refreshes of the window's display, as turns of the event loop: what paces the frames on iOS
/// (`ios::FrameLink`), and a stand-in for it in the tests, which have no display.
pub(super) trait DisplayLink {
  /// Starts or stops the refreshes. While they run each of them wakes the loop. Stopped, a refresh already noted is
  /// forgotten.
  fn set_running(&mut self, running: bool);

  /// Whether the display refreshed since the last call, while running.
  fn take_due(&mut self) -> bool;
}

#[derive(Default)]
pub(super) struct FrameSource {
  pacing: FramePacing,
  /// A frame was asked for and has not started.
  pending: bool,
  /// What paces the frames where the display's refreshes do; `None` where winit's redraws do.
  link: Option<Box<dyn DisplayLink>>,
  /// Since when the display has refreshed with no frame wanted.
  idle_since: Option<Instant>,
}

/// How long the display's refreshes are still listened to after the last frame that was wanted.
const IDLE_REFRESHES: std::time::Duration = std::time::Duration::from_millis(500);

impl FrameSource {
  /// The window was made: `link` paces its frames from here on.
  #[cfg(any(target_os = "ios", test))]
  pub(super) fn attach(&mut self, link: Box<dyn DisplayLink>) {
    self.link = Some(link);
  }

  /// Takes what the window's events say about its frames: whether it can be seen, and whether it may now be on
  /// another display.
  pub(super) fn handle_event(&mut self, event: &WindowEvent) {
    self.pacing.handle_event(event);
  }

  /// The system gave the window a surface to be seen in, or took it. winit has no event for it on Android.
  #[cfg(target_os = "android")]
  pub(super) fn set_shown(&mut self, shown: bool, tree: &mut Tree) {
    self.pacing.set_occluded(!shown, tree);
  }

  /// Asks for a frame, once until it starts.
  pub(super) fn request(&mut self, window: Option<&Window>) {
    if self.pending {
      return;
    }
    if let Some(link) = &mut self.link {
      self.pending = true;
      link.set_running(true);
    } else if let Some(window) = window {
      self.pending = true;
      window.request_redraw();
    }
  }

  /// Asks the tree for the next frame its timelines need, now or when it is due. To be called before the
  /// tree's scheduled redraws are ticked.
  pub(super) fn request_timeline_frame(&mut self, tree: &mut Tree, window: Option<&Window>, now: Instant) {
    if self.link.is_some() {
      self.pacing.request_frame(tree, || std::time::Duration::ZERO, now);
      return;
    }
    self
      .pacing
      .request_frame(tree, || super::frame_pacing::refresh_interval(window), now);
  }

  /// [`Self::request_timeline_frame`] after a frame the loop presented by itself, for what began with that frame:
  /// the turn's own request came before it.
  ///
  /// Where the display's refreshes pace the frames, the tree is asked for nothing now. The next frame is due at
  /// once there, and a redraw the tree wants is one a playing video has the loop present in its next turn: it
  /// would present one frame after the other. The next refresh wakes the loop, and the request of that turn is
  /// the frame's.
  pub(super) fn request_frame_after_present(&mut self, tree: &mut Tree, window: Option<&Window>, now: Instant) {
    let Some(link) = &mut self.link else {
      self.request_timeline_frame(tree, window, now);
      return;
    };
    if self.pacing.hidden() {
      return;
    }
    let next = next_change(tree, now);
    // What changes at once may name the time it was asked at, which is after `now`.
    let now = now.max(Instant::now());
    match next {
      Some(changes_at) if changes_at > now => tree.request_redraw_at(changes_at),
      Some(_) => link.set_running(true),
      None => {}
    }
  }

  /// Whether the shell is to present a frame in this turn of the loop, without waiting for an event: the
  /// display refreshed and a frame is wanted, `wanted` by the tree or asked for. Where winit delivers frames
  /// as events it never is. Stops what paces the frames once none is wanted.
  pub(super) fn take_due(&mut self, wanted: bool) -> bool {
    if let Some(link) = &mut self.link {
      let wanted = self.pending || wanted;
      if !wanted {
        // The refreshes go on for a while with no frame wanted. A finger's move may reach the loop after the
        // refresh it is for: the refresh is then still there to be taken, and the frame is not put off to the
        // next one. And a display that is presented to in fits and starts lowers its rate, after which a frame
        // waits for a drawable: measured on an iPhone 17, a screen dragged by a finger drew 90 frames a second
        // with the refreshes stopped at once, a third of them 8 ms late.
        let now = Instant::now();
        if now.duration_since(*self.idle_since.get_or_insert(now)) >= IDLE_REFRESHES {
          link.set_running(false);
          self.idle_since = None;
        }
        return false;
      }
      self.idle_since = None;
      return link.take_due();
    }
    false
  }

  /// The display's refresh interval, for the profiler; read from the window at most once a second.
  #[cfg(feature = "perf_profile")]
  pub(super) fn refresh_interval(&mut self, window: Option<&Window>, now: Instant) -> std::time::Duration {
    self
      .pacing
      .refresh_interval(|| super::frame_pacing::refresh_interval(window), now)
  }

  /// Whether the window could not be seen when the last frame from time was asked for.
  pub(super) fn hidden(&self) -> bool {
    self.pacing.hidden()
  }

  /// Whether a frame was asked for and has not started.
  pub(super) fn pending(&self) -> bool {
    self.pending
  }

  /// A frame starts, or the one asked for will not come: the next request asks anew.
  pub(super) fn settle(&mut self) {
    self.pending = false;
  }

  pub(super) fn presented(&mut self, frame: PresentedFrame) {
    self.pacing.presented(frame);
  }
}
