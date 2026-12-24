//! What the shell asks for while a video plays and in the moment after it has left the window: its frames are
//! presented directly from the loop then, and winit is asked for none. The tests run the shell's own window through
//! the loop's turns, with a tree whose engine draws nothing and no window of the system's. Those of a display link
//! (iOS) have a stand-in for the link and nothing else: what asks for frames is the shell's own.

use std::{
  cell::Cell,
  rc::Rc,
  time::{Duration, Instant},
};

use raw_window_handle::{DisplayHandle, WindowHandle};
use winit::window::WindowAttributes;

use super::{
  CONTINUOUS_REDRAW_GRACE, ManagedWindow,
  frame_pacing::PresentedFrame,
  frame_pacing_tests::TestSurface,
  frame_source::DisplayLink,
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
/// How long a refresh of the tests' display takes.
const REFRESH: Duration = Duration::from_millis(8);

struct NoEngine;

impl RenderEngine for NoEngine {
  fn resize(&mut self, _width: u32, _height: u32) {}

  fn render(&mut self, _list: &RenderList, _window: WindowHandle<'_>, _display: DisplayHandle<'_>) -> bool {
    true
  }
}

/// The refreshes of a display that refreshes when the test says so.
#[derive(Clone, Default)]
struct TestLink {
  running: Rc<Cell<bool>>,
  due: Rc<Cell<bool>>,
}

impl DisplayLink for TestLink {
  fn set_running(&mut self, running: bool) {
    self.running.set(running);
    if !running {
      self.due.set(false);
    }
  }

  fn take_due(&mut self) -> bool {
    self.due.take()
  }
}

/// The main window's part of the loop.
struct Loop {
  app: App,
  main: ManagedWindow,
  video: ImageData,
  link: Option<TestLink>,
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
      video,
      link: None,
      redraw_pending: false,
      frames: 0,
    };
    shell.main.tree.request_redraw();
    shell.draw();
    shell.video_frame();
    shell
  }

  /// The same, where the display's refreshes pace the frames.
  fn with_a_video_and_a_link() -> Self {
    let mut shell = Self::with_a_video();
    let link = TestLink::default();
    shell.main.frames.attach(Box::new(link.clone()));
    shell.link = Some(link);
    shell
  }

  /// The next frame of the video comes.
  fn video_frame(&self) {
    self.video.set_streaming_rgba(vec![0; 16 * 9 * 4]);
  }

  fn link_runs(&self) -> bool {
    self.link.as_ref().is_some_and(|link| link.running.get())
  }

  /// The display refreshes, which wakes the loop.
  fn refresh(&mut self) -> LoopWait {
    let link = self.link.as_ref().expect("a link");
    assert!(link.running.get(), "nothing refreshes");
    link.due.set(true);
    self.turn()
  }

  /// Shows the page that takes the video's place, and appears.
  fn show_the_page(&mut self) {
    self.main.tree.set_root(Row::new().child(appearing_page(APPEARS_IN)));
    self.main.tree.request_redraw();
    self.frames = 0;
  }

  fn draw(&mut self) {
    self.main.frames.settle();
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
    let has_video = self.main.video_to_present(now);
    let frame_due = self.main.take_frame_due();
    let drawn_directly = has_video || frame_due;
    if drawn_directly {
      self.draw();
    }
    let now = now.max(Instant::now());
    if self.main.redraw_left(drawn_directly, now) {
      self.main.check_redraw();
      // With no link it is winit that is asked, of a window there is none of here.
      self.redraw_pending = self.link.is_none();
    }
    let needs = LoopNeeds {
      continuous_video: self.main.video_to_present(now),
      redraw_pending: self.redraw_pending || self.main.frames.pending(),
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

  /// Turns with the display's refreshes until they stop, each of which shows one frame at most. The loop never
  /// takes a turn at once: what it waits for is the next refresh.
  fn run_until_the_link_stops(&mut self) {
    let end = Instant::now() + Duration::from_secs(20);
    while self.link_runs() {
      assert!(Instant::now() < end, "the display refreshes for nothing");
      std::thread::sleep(REFRESH);
      let before = self.frames;
      let wait = self.refresh();
      assert_ne!(wait, LoopWait::Poll, "after {} frames", self.frames);
      assert!(self.frames <= before + 1, "a refresh shows one frame");
    }
  }
}

fn appearing_page(appears_in: Duration) -> Rect {
  let appears = Animation::new(APPEAR).duration(appears_in).linear();
  Rect::new(160.0, 90.0).background("#2563eb").animation(appears)
}

/// A page takes the video's place and appears by an animation. Its first frame, which shows nothing of it yet, is
/// presented directly, for a video was there a moment ago; the frames after it come all the same.
#[test]
fn a_page_that_follows_a_video_appears_whole_with_nothing_to_wake_the_loop() {
  let mut shell = Loop::with_a_video();
  shell.run_until_it_waits();
  assert_eq!(shell.frames, 2, "the video's frame is presented from the loop");

  shell.show_the_page();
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

/// Beside a playing video, with a link, whose next frame is due at once: an animation moves once a refresh. After a
/// frame the loop presents by itself it waits for the next refresh, and does not turn at once.
#[test]
fn an_animation_beside_a_video_is_drawn_once_a_refresh() {
  let mut shell = Loop::with_a_video_and_a_link();
  let video = Video::new(shell.video.clone()).size(160.0, 90.0);
  let animated = appearing_page(Duration::from_millis(200));
  shell.main.tree.set_root(Row::new().child(video).child(animated));
  shell.main.tree.request_redraw();
  shell.draw();
  shell.frames = 0;

  let mut refreshes = 0;
  while shell.main.tree.has_active_timeline() {
    // Every fourth refresh brings a frame of the video too, which is presented as it comes.
    if refreshes % 4 == 0 {
      shell.video_frame();
      let before = shell.frames;
      assert_eq!(shell.turn(), LoopWait::Wait, "the loop waits for the refresh");
      assert_eq!(shell.frames, before + 1, "the video's frame is presented");
      assert!(!shell.main.tree.needs_redraw());
    }
    if !shell.main.tree.has_active_timeline() {
      break;
    }
    std::thread::sleep(REFRESH);
    let before = shell.frames;
    assert_eq!(shell.refresh(), LoopWait::Wait, "the loop waits for the refresh");
    assert_eq!(shell.frames, before + 1, "a refresh brings one frame of the animation");
    refreshes += 1;
  }
  assert!(refreshes > 2, "{refreshes} refreshes");
  shell.run_until_the_link_stops();
  assert_eq!(shell.turn(), LoopWait::Wait);
}

/// A video by itself needs no refresh: its frames wake the loop.
#[test]
fn a_video_alone_leaves_the_link_stopped() {
  let mut shell = Loop::with_a_video_and_a_link();
  for frame in 2..5 {
    assert_eq!(shell.turn(), LoopWait::Wait);
    assert_eq!(shell.frames, frame);
    assert!(!shell.link_runs());
    shell.video_frame();
  }
}

/// The refreshes bring the page that follows a video, those within the moment after the video and those after that
/// moment, and stop when it is there.
#[test]
fn a_page_that_follows_a_video_appears_with_the_refreshes_of_a_link() {
  // How much of the moment after the video is left as the page comes: all of it, and half of the animation.
  for left in [CONTINUOUS_REDRAW_GRACE, APPEARS_IN / 2] {
    let mut shell = Loop::with_a_video_and_a_link();
    assert_eq!(shell.turn(), LoopWait::Wait);
    shell.show_the_page();
    let began = Instant::now();
    shell.main.continuous_redraw_until = Some(began + left);
    assert_eq!(shell.turn(), LoopWait::Wait, "with {left:?} left");
    assert!(shell.link_runs(), "nothing would wake the loop, with {left:?} left");
    shell.run_until_the_link_stops();

    assert!(
      !shell.main.tree.has_active_timeline(),
      "{} frames, with {left:?} left",
      shell.frames
    );
    assert!(began.elapsed() >= APPEARS_IN);
    assert!(shell.frames > 2, "{} frames, with {left:?} left", shell.frames);
    assert_eq!(shell.turn(), LoopWait::Wait);
    assert!(!shell.link_runs());
  }
}

/// What changes later is waited for with the refreshes stopped.
#[test]
fn an_animation_that_starts_later_is_waited_for_without_the_link() {
  let mut shell = Loop::with_a_video_and_a_link();
  assert_eq!(shell.turn(), LoopWait::Wait);
  let starts_in = Duration::from_secs(60);
  let later = Animation::new(APPEAR).delay(starts_in).duration(APPEARS_IN).linear();
  shell
    .main
    .tree
    .set_root(Row::new().child(Rect::new(160.0, 90.0).background("#2563eb").animation(later)));
  shell.main.tree.request_redraw();
  let began = Instant::now();
  let LoopWait::WaitUntil(at) = shell.turn() else {
    panic!("the loop waits until the animation starts");
  };
  assert!(at >= began + starts_in, "it wakes {:?} after", at - began);
  assert!(!shell.link_runs());
}

/// With a link too a redraw is asked for when the moment after a video ends before the direct present: the next
/// refresh brings it.
#[test]
fn a_redraw_left_as_the_moment_after_a_video_ends_comes_with_the_next_refresh() {
  let mut shell = Loop::with_a_video_and_a_link();
  assert_eq!(shell.turn(), LoopWait::Wait);
  shell.main.tree.request_redraw();
  shell.main.tick();
  let before = shell.frames;
  shell.present_and_wait(Instant::now() + 2 * CONTINUOUS_REDRAW_GRACE);
  assert_eq!(shell.frames, before);
  assert!(shell.link_runs());
  assert_eq!(shell.refresh(), LoopWait::Wait);
  assert_eq!(shell.frames, before + 1);
  assert!(!shell.main.tree.needs_redraw());
}
