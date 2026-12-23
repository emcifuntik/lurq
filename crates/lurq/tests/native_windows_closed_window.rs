//! A real window the app opened and closed again leaves nothing behind while the app runs: its render engine is let
//! go of, with the frame extension of the app's in it, and so are its components and what they keep. On the render
//! thread and on the UI thread. The windows are off the screen. Runs on Windows; other hosts do nothing.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
  // A process has one event loop, and which thread draws is settled as it starts.
  const THREAD: &str = "LURQ_RENDER_THREAD";
  if std::env::var_os("LURQ_CLOSED_WINDOW_TEST").is_some() {
    return closed::run();
  }
  for thread in ["1", "0"] {
    let status = std::process::Command::new(std::env::current_exe().expect("the test knows its own path"))
      .env("LURQ_CLOSED_WINDOW_TEST", "1")
      .env(THREAD, thread)
      .status()
      .expect("the test starts again");
    assert!(status.success(), "a closed window failed with {THREAD}={thread}");
  }
  println!("closed windows left nothing behind, on both threads");
}

#[cfg(windows)]
mod closed {
  use std::{
    sync::{
      Arc,
      atomic::{AtomicUsize, Ordering},
      mpsc,
    },
    time::{Duration, Instant},
  };

  use lurq::{
    app::{
      App, Tree, WindowOpener, WindowOptions,
      component::Component,
      ctx::Ctx,
      wgpu_render::{SharedWgpuContext, WgpuFrameExtension, WgpuFrameInfo, WgpuRenderEngine},
      window::WindowHandle,
      winit_shell::WinitWindow,
    },
    components::{Column, Text},
    node::Element,
  };

  /// How many windows are opened, one after another.
  const WINDOWS: usize = 4;

  /// How often each thing was told, by all the windows but the main one.
  #[derive(Default)]
  struct Told {
    prepared: AtomicUsize,
    shut_down: AtomicUsize,
    unmounted: AtomicUsize,
    child_unmounted: AtomicUsize,
    freed: AtomicUsize,
  }

  impl Told {
    fn closed(&self) -> [usize; 4] {
      [&self.shut_down, &self.unmounted, &self.child_unmounted, &self.freed].map(|count| count.load(Ordering::SeqCst))
    }
  }

  struct Extension(Arc<Told>, bool);
  impl WgpuFrameExtension for Extension {
    fn prepare(&mut self, _gpu: &SharedWgpuContext, _frame: WgpuFrameInfo<'_>) {
      if !std::mem::replace(&mut self.1, true) {
        self.0.prepared.fetch_add(1, Ordering::SeqCst);
      }
    }
    fn shutdown(&mut self) {
      self.0.shut_down.fetch_add(1, Ordering::SeqCst);
    }
  }

  struct Main;
  impl Component for Main {
    type Props = ();
    fn create(_ctx: &mut Ctx) -> Self {
      Self
    }
    fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
      Text::new("The main window")
    }
  }

  /// What a component of the window keeps, freed with it.
  struct Kept(Arc<Told>);
  impl Drop for Kept {
    fn drop(&mut self) {
      self.0.freed.fetch_add(1, Ordering::SeqCst);
    }
  }

  struct Opened(Kept);
  impl Component for Opened {
    type Props = Counted;
    fn create(ctx: &mut Ctx) -> Self {
      Self(Kept(ctx.props::<Counted>().0.clone()))
    }
    fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
      Column::new().child(ctx.mount::<Child>(Counted(self.0.0.clone())))
    }
    fn on_unmounted(&self) {
      self.0.0.unmounted.fetch_add(1, Ordering::SeqCst);
    }
  }

  struct Child(Arc<Told>);
  impl Component for Child {
    type Props = Counted;
    fn create(ctx: &mut Ctx) -> Self {
      Self(ctx.props::<Counted>().0.clone())
    }
    fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
      Text::new("Opened")
    }
    fn on_unmounted(&self) {
      self.0.child_unmounted.fetch_add(1, Ordering::SeqCst);
    }
  }

  #[derive(Clone)]
  struct Counted(Arc<Told>);
  impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
      Arc::ptr_eq(&self.0, &other.0)
    }
  }

  impl lurq::app::component::DevtoolsInspectable for Counted {}

  /// A panic of the thread that watches would leave the windows open.
  fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(1);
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

  fn watch(opener: WindowOpener, main: WindowHandle, told: Arc<Told>) {
    // More of them by hand, to see what the process's memory does.
    let windows = std::env::var("LURQ_CLOSED_WINDOWS")
      .ok()
      .and_then(|count| count.parse().ok())
      .unwrap_or(WINDOWS);
    for number in 1..=windows {
      let (send, opened) = mpsc::channel();
      let counted = Counted(told.clone());
      opener.open_with(
        WindowOptions::new("lurq closed window", 240, 120).position(-12000, -12000),
        move |app, tree| {
          let told = counted.0.clone();
          tree.set_render_engine_factory(move || {
            Box::new(WgpuRenderEngine::new().with_frame_extension(Extension(told.clone(), false)))
          });
          tree.mount_root::<Opened>(app, counted);
          let _ = send.send(tree.window().handle());
        },
      );
      // The loop is woken for what the window is asked.
      main.set_title(format!("lurq closed windows: {number}"));
      let Ok(window) = opened.recv_timeout(Duration::from_secs(20)) else {
        fail("the window was not opened");
      };
      until("the window is drawn", || told.prepared.load(Ordering::SeqCst) == number);
      window.close();
      let started = Instant::now();
      while told.closed() != [number; 4] && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
      }
      if told.closed() != [number; 4] && std::env::var_os("LURQ_CLOSED_WINDOWS").is_none() {
        fail(&format!(
          "{number} windows were closed; shut down, unmounted, their child unmounted, freed: {:?}",
          told.closed()
        ));
      }
      if number % 10 == 0 {
        println!("{number} closed: {:?}", told.closed());
        std::thread::sleep(Duration::from_millis(500));
      }
    }
    main.close();
    std::thread::sleep(Duration::from_secs(20));
    fail("the main window did not close");
  }

  pub fn run() {
    let told = Arc::new(Told::default());
    let (mut app, mut tree) = (App::new(), Tree::new());
    tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
    tree.mount_root::<Main>(&mut app, ());
    let (opener, main) = (app.window_opener(), tree.window().handle());
    std::thread::spawn(move || watch(opener, main, told));
    WinitWindow::new(app, tree)
      .with_title("lurq closed windows")
      .with_size(300, 200)
      .with_position(-12000, -12000)
      .with_start_without_focus(true)
      .run();
  }
}
