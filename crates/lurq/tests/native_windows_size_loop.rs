//! A real window's animation goes on while the person holds the window by its edge: Windows runs a loop of its own
//! then, in which winit's has no turns. On the render thread and on the UI thread. The window is off the screen and is
//! put into that loop by a command, as its system menu's Size does. Runs on Windows; other hosts do nothing.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
  // A process has one event loop, and which thread draws is settled as it starts.
  const THREAD: &str = "LURQ_RENDER_THREAD";
  if std::env::var_os("LURQ_SIZE_LOOP_TEST").is_some() {
    return held::run();
  }
  for thread in ["1", "0"] {
    let status = std::process::Command::new(std::env::current_exe().expect("the test knows its own path"))
      .env("LURQ_SIZE_LOOP_TEST", "1")
      .env(THREAD, thread)
      .status()
      .expect("the test starts again");
    assert!(
      status.success(),
      "a window held by its edge failed with {THREAD}={thread}"
    );
  }
  println!("a window held by its edge went on with its animation, on both threads");
}

#[cfg(windows)]
mod held {
  use std::{
    sync::{
      Arc,
      atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
  };

  use lurq::{
    app::{App, Tree, component::Component, ctx::Ctx, wgpu_render::WgpuRenderEngine, winit_shell::WinitWindow},
    components::Column,
    node::Element,
    ui::Spinner,
  };
  use windows::{
    Win32::{
      Foundation::{HWND, LPARAM, POINT, WPARAM},
      UI::WindowsAndMessaging::{
        FindWindowW, GUI_INMOVESIZE, GUITHREADINFO, GetCursorPos, GetGUIThreadInfo, GetWindowThreadProcessId,
        PostMessageW, SC_SIZE, SetCursorPos, WM_CANCELMODE, WM_CLOSE, WM_SYSCOMMAND,
      },
    },
    core::HSTRING,
  };

  /// How long the window is held with nothing moving.
  const HELD: Duration = Duration::from_millis(600);
  /// How many frames it draws meanwhile at least: far fewer than any display takes, for a busy machine.
  const FRAMES: u32 = 8;

  struct Root;
  impl Component for Root {
    type Props = ();
    fn create(_ctx: &mut Ctx) -> Self {
      Self
    }
    fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
      Column::new().padding(20.0).child(Spinner::new())
    }
  }

  fn until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
      if started.elapsed() > Duration::from_secs(20) {
        fail(&format!("timed out: {what}"));
      }
      std::thread::sleep(Duration::from_millis(5));
    }
  }

  /// A panic of the thread that watches would leave the window open.
  fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(1);
  }

  /// Whether the window's thread is in the system's loop of a move or a resize.
  fn is_held(window: HWND) -> bool {
    let mut info = GUITHREADINFO {
      cbSize: size_of::<GUITHREADINFO>() as u32,
      ..Default::default()
    };
    // SAFETY: `info` is told its size and outlives the call.
    unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(window, None), &mut info) }.is_ok()
      && info.flags.contains(GUI_INMOVESIZE)
  }

  fn post(window: HWND, message: u32, word: u32) {
    // SAFETY: a message with no pointer in it.
    if let Err(error) = unsafe { PostMessageW(Some(window), message, WPARAM(word as usize), LPARAM(0)) } {
      fail(&format!("the message was not posted: {error}"));
    }
  }

  fn watch(title: &str, frames: &AtomicU32) {
    let mut found = None;
    until("the window opens", || {
      // SAFETY: the title outlives the call.
      found = unsafe { FindWindowW(None, &HSTRING::from(title)) }.ok();
      found.is_some()
    });
    let window = found.unwrap();
    until("the animation starts", || frames.load(Ordering::Relaxed) > 20);
    // The system puts the mouse on a window that is resized from its menu.
    let mut mouse = POINT::default();
    // SAFETY: `mouse` outlives the call.
    let known = unsafe { GetCursorPos(&mut mouse) }.is_ok();
    post(window, WM_SYSCOMMAND, SC_SIZE);
    until("the window is held", || is_held(window));
    // What the loop had to do as it began is done.
    std::thread::sleep(Duration::from_millis(100));
    let before = frames.load(Ordering::Relaxed);
    std::thread::sleep(HELD);
    let drawn = frames.load(Ordering::Relaxed) - before;
    let still_held = is_held(window);
    post(window, WM_CANCELMODE, 0);
    until("the window is let go of", || !is_held(window));
    if known {
      // SAFETY: no pointer is given.
      let _ = unsafe { SetCursorPos(mouse.x, mouse.y) };
    }
    if !still_held {
      fail("the window was let go of too soon to tell");
    }
    if drawn < FRAMES {
      fail(&format!("{drawn} frames in {HELD:?} while the window was held"));
    }
    println!("{drawn} frames in {HELD:?} while the window was held");
    // Closed while it is held, it goes, and the program ends: `run` returns.
    post(window, WM_SYSCOMMAND, SC_SIZE);
    until("the window is held again", || is_held(window));
    post(window, WM_CLOSE, 0);
    std::thread::sleep(Duration::from_millis(300));
    if known {
      // SAFETY: no pointer is given.
      let _ = unsafe { SetCursorPos(mouse.x, mouse.y) };
    }
    std::thread::sleep(Duration::from_secs(10));
    fail("the window did not close while it was held");
  }

  pub fn run() {
    let title = format!("lurq size loop {}", std::process::id());
    let frames = Arc::new(AtomicU32::new(0));
    let (mut app, mut tree) = (App::new(), Tree::new());
    tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
    tree.mount_root::<Root>(&mut app, ());
    let painted = frames.clone();
    std::thread::spawn({
      let title = title.clone();
      move || watch(&title, &frames)
    });
    WinitWindow::new(app, tree)
      .with_title(&title)
      .with_size(300, 200)
      .with_position(-12000, -12000)
      .with_start_without_focus(true)
      .on_paint(move |_, _, _| {
        painted.fetch_add(1, Ordering::Relaxed);
      })
      .run();
  }
}
