//! What the shell asks for while a video plays and in the moment after it has left the window: its frames are
//! presented directly from the loop then, and winit is asked for none. The tests run the shell's own window through
//! the loop's turns, with a tree whose engine draws nothing and no window of the system's.

use std::time::{Duration, Instant};

use raw_window_handle::{DisplayHandle, WindowHandle};
use winit::window::WindowAttributes;

use super::{
  CONTINUOUS_REDRAW_GRACE, ManagedWindow,
  frame_pacing::PresentedFrame,
  frame_pacing_tests::TestSurface,
  loop_wait::{LoopNeeds, LoopWait},
};
use crate::{
  animation::{AnimatableProperty, Animation, Keyframes, KeyframesId},
  app::{App, Tree, render_engine::RenderEngine},
  components::{Rect, Row, Video},
  images::ImageData,
  layout::render_list::RenderList,
};

const APPEAR: KeyframesId = KeyframesId::new(43);
const APPEARS_IN: Duration = Duration::from_millis(120);

struct NoEngine;

impl RenderEngine for NoEngine {
  fn resize(&mut self, _width: u32, _height: u32) {}

  fn render(&mut self, _list: &RenderList, _window: WindowHandle<'_>, _display: DisplayHandle<'_>) -> bool {
    true
  }
}

/// The main window's part of the loop.
struct Loop {
  app: App,
  main: ManagedWindow,
  /// Winit was asked for a redraw, whose event is on its way.
  redraw_pending: bool,
  frames: usize,
}

impl Loop {
  /// A window that shows a video, whose first frame is drawn and whose second came.
  fn with_a_video() -> Self {
    let mut tree = Tree::new();
    tree.register_keyframes(
      Keyframes::new(APPEAR)
        .frame(0.0, |f| {
          f.set(AnimatableProperty::Opacity, 0.0);
        })
        .frame(1.0, |f| {
          f.set(AnimatableProperty::Opacity, 1.0);
        }),
    );
    tree.resize(200, 100);
    tree.set_render_engine_factory(|| Box::new(NoEngine));
    let video = ImageData::streaming_rgba(vec![0; 16 * 9 * 4], 16, 9);
    tree.set_root(Row::new().child(Video::new(video.clone()).size(160.0, 90.0)));
    let attributes = WindowAttributes::default();
    let main = ManagedWindow::new(Box::new(tree), attributes, false, None, None, None, None, None, false);
    let mut shell = Self {
      app: App::new(),
      main,
      redraw_pending: false,
      frames: 0,
    };
    shell.main.tree.request_redraw();
    shell.draw();
    video.set_streaming_rgba(vec![0; 16 * 9 * 4]);
    shell
  }

  fn draw(&mut self) {
    let started = Instant::now();
    if self.main.tree.pass(&mut self.app, &TestSurface).rendered {
      self.frames += 1;
      self.main.frames.presented(PresentedFrame {
        started,
        presented: Instant::now(),
      });
    }
  }

  /// A turn, as `about_to_wait` takes it after the events: how the loop waits for the next one.
  fn turn(&mut self) -> LoopWait {
    if std::mem::take(&mut self.redraw_pending) {
      self.draw();
    }
    self.main.tick();
    self.present_and_wait(Instant::now())
  }

  /// What a turn does after the tick, at `now`.
  fn present_and_wait(&mut self, now: Instant) -> LoopWait {
    let drawn_directly = self.main.video_to_present(now);
    if drawn_directly {
      self.draw();
    }
    let now = now.max(Instant::now());
    self.redraw_pending = self.main.redraw_left(drawn_directly, now);
    let needs = LoopNeeds {
      continuous_video: self.main.video_to_present(now),
      redraw_pending: self.redraw_pending,
      polling: self.main.needs_polling(),
      next_redraw: self.main.tree.next_scheduled_redraw(),
      next_timer: self.main.tree.next_timer_at(),
    };
    LoopWait::of(needs, now)
  }

  /// Turns until the loop waits for good, with nothing from outside to wake it.
  fn run_until_it_waits(&mut self) {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
      match self.turn() {
        LoopWait::Wait if !self.redraw_pending => return,
        LoopWait::WaitUntil(at) => std::thread::sleep(at.saturating_duration_since(Instant::now())),
        LoopWait::Wait | LoopWait::Poll => {}
      }
    }
    panic!("the loop never waits");
  }
}

/// A page takes the video's place and appears by an animation. Its first frame, which shows nothing of it yet, is
/// presented directly, for a video was there a moment ago; the frames after it come all the same.
#[test]
fn a_page_that_follows_a_video_appears_whole_with_nothing_to_wake_the_loop() {
  let mut shell = Loop::with_a_video();
  shell.run_until_it_waits();
  assert_eq!(shell.frames, 2, "the video's frame is presented from the loop");

  let appears = Animation::new(APPEAR)
    .duration_ms(APPEARS_IN.as_millis() as u64)
    .linear();
  let page = Rect::new(160.0, 90.0).background("#2563eb").animation(appears);
  shell.main.tree.set_root(Row::new().child(page));
  shell.main.tree.request_redraw();
  shell.frames = 0;
  let began = Instant::now();
  shell.run_until_it_waits();

  assert!(
    !shell.main.tree.has_active_timeline(),
    "the loop went to sleep after {} frames with the animation at its start",
    shell.frames
  );
  let took = began.elapsed();
  assert!(took >= APPEARS_IN, "over after {took:?} and {} frames", shell.frames);
  assert!(shell.frames > 2, "{} frames of the animation", shell.frames);
}

/// The tick leaves a redraw to the direct present as long as a video was there a moment ago. When that moment ends
/// before the present, winit is asked for it.
#[test]
fn a_redraw_is_asked_for_when_the_moment_after_a_video_ends_within_a_turn() {
  let mut shell = Loop::with_a_video();
  shell.run_until_it_waits();
  shell.main.tree.request_redraw();
  shell.main.tick();
  let too_late = Instant::now() + 2 * CONTINUOUS_REDRAW_GRACE;
  shell.present_and_wait(too_late);
  assert!(shell.redraw_pending, "the redraw is winit's to bring");

  assert_eq!(shell.turn(), LoopWait::Wait);
  assert!(
    !shell.main.tree.needs_redraw() && !shell.redraw_pending,
    "and is drawn once"
  );
}

/// A window no one sees presents nothing for its video, and asks winit for nothing in place of it: winit's event
/// would be put off for the video's sake, and asked for again at once, for as long as the window is hidden.
#[test]
fn a_hidden_window_with_a_video_asks_for_no_redraw() {
  let mut shell = Loop::with_a_video();
  shell.main.tree.window().set_minimized(true);
  shell.main.tree.request_redraw();
  assert_eq!(shell.turn(), LoopWait::Wait);
  assert!(!shell.redraw_pending);
  assert_eq!(shell.frames, 1);
}
