//! Main-thread AppKit integration test (the ordinary Rust test harness runs tests on worker threads): a frame of a new
//! size is shown with the window's new size, in one transaction of Core Animation's, so that the window is not seen
//! stretched while it is resized; and of several sizes in one turn of the loop the last is the one drawn. On the
//! render thread and on the UI thread. Runs on macOS; other hosts do nothing.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
  // A process has one event loop, and which thread draws is settled as it starts.
  const THREAD: &str = "LURQ_RENDER_THREAD";
  if std::env::var_os("LURQ_RESIZE_TEST").is_some() {
    return macos::run();
  }
  for thread in ["1", "0"] {
    let status = std::process::Command::new(std::env::current_exe().expect("the test knows its own path"))
      .env("LURQ_RESIZE_TEST", "1")
      .env(THREAD, thread)
      .status()
      .expect("the test starts again");
    assert!(status.success(), "resizing failed with {THREAD}={thread}");
  }
  println!("frames of a new size were shown with the window's size, on both threads");
}

#[cfg(target_os = "macos")]
mod macos {
  use std::{
    cell::Cell,
    sync::OnceLock,
    time::{Duration, Instant},
  };

  use lurq::{
    app::{
      App, Tree, WindowHandle, component::Component, ctx::Ctx, wgpu_render::WgpuRenderEngine, winit_shell::WinitWindow,
    },
    components::Text,
    node::Element,
  };
  use objc2::{
    ClassType, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
    sel,
  };
  use objc2_app_kit::NSApplication;
  use objc2_foundation::{MainThreadMarker, NSRect, NSSize};

  static WINDOW: OnceLock<WindowHandle> = OnceLock::new();

  thread_local! {
    static RESIZED: Cell<bool> = const { Cell::new(false) };
  }

  struct Root;
  impl Component for Root {
    type Props = ();
    fn create(ctx: &mut Ctx) -> Self {
      assert!(WINDOW.set(ctx.window()).is_ok());
      Self
    }
    fn render(&self, _: &mut Ctx) -> impl Into<Element> {
      Text::new("Resized")
    }
  }

  fn window() -> Retained<AnyObject> {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("on the main thread"));
    let window = app.windows().objectAtIndex(0);
    // SAFETY: a window is an object.
    unsafe { Retained::cast_unchecked(window) }
  }

  /// The window's `CAMetalLayer`: its view's, or one in it.
  fn metal_layer() -> Retained<AnyObject> {
    fn find(layer: Retained<AnyObject>) -> Option<Retained<AnyObject>> {
      // SAFETY: a `CALayer` and its sublayers.
      unsafe {
        if msg_send![&*layer, isKindOfClass: objc2::class!(CAMetalLayer)] {
          return Some(layer);
        }
        let layers: Option<Retained<AnyObject>> = msg_send![&*layer, sublayers];
        let layers = layers?;
        let count: usize = msg_send![&*layers, count];
        (0..count).find_map(|index| find(msg_send![&*layers, objectAtIndex: index]))
      }
    }
    // SAFETY: a window has a content view, which winit gives a layer.
    let layer = unsafe {
      let view: Retained<AnyObject> = msg_send![&*window(), contentView];
      msg_send![&*view, layer]
    };
    find(layer).expect("the window has a Metal layer")
  }

  /// The size of the frames asked of the layer, and whether they are shown with its transaction.
  fn frames() -> (NSSize, bool) {
    let layer = metal_layer();
    // SAFETY: a `CAMetalLayer`'s properties.
    unsafe {
      (
        msg_send![&*layer, drawableSize],
        msg_send![&*layer, presentsWithTransaction],
      )
    }
  }

  /// The size of the window's content, in pixels.
  fn content() -> NSSize {
    // SAFETY: the window's view and its bounds.
    unsafe {
      let view: Retained<AnyObject> = msg_send![&*window(), contentView];
      let bounds: NSRect = msg_send![&*view, bounds];
      let size: NSSize = msg_send![&*view, convertSizeToBacking: bounds.size];
      size
    }
  }

  fn resize(by: f64) {
    // SAFETY: the window's frame, on the main thread.
    unsafe {
      let mut frame: NSRect = msg_send![&*window(), frame];
      frame.size.width += by;
      let _: () = msg_send![&*window(), setFrame: frame, display: true];
    }
  }

  define_class!(
    // SAFETY: `NSObject` asks nothing of what is made of it, and there is no `Drop`.
    #[unsafe(super(NSObject))]
    struct Turn;

    impl Turn {
      /// Resizes the window as AppKit does: from the loop, with no event of winit's being handled.
      // SAFETY: the signature of a selector performed with an object.
      #[unsafe(method(resize:))]
      fn resize(&self, _: Option<&AnyObject>) {
        assert_eq!(frames(), (content(), false), "a window at rest presents its frames by themselves");
        resize(60.0);
        let first = content();
        assert_eq!(frames(), (first, true), "a frame of the new size, in the transaction with that size");
        resize(60.0);
        assert_ne!(content(), first);
        assert_eq!(frames(), (first, true), "the transaction has a frame: the next waits for its end");
        RESIZED.set(true);
      }
    }
  );

  pub fn run() {
    let mut app = App::new();
    let mut tree = Tree::new();
    tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
    tree.mount_root::<Root>(&mut app, ());
    let started = Instant::now();
    let mut asked = None;
    let mut resized = None;
    let nudged = std::thread::spawn(move || {
      // A command of a window wakes the loop, and so its ticks: see `native_macos_occluded_capture`.
      for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(window) = WINDOW.get() {
          window.set_title("lurq resize");
        }
      }
    });
    WinitWindow::new(app, tree)
      .with_title("lurq resize")
      .with_size(400, 240)
      .on_tick(move |_, _| {
        assert!(
          started.elapsed() < Duration::from_secs(10),
          "the window was not resized"
        );
        if asked.is_none() && started.elapsed() > Duration::from_millis(700) {
          // SAFETY: an object that answers the selector, kept by the loop until it did.
          unsafe {
            let turn: Retained<Turn> = msg_send![Turn::class(), new];
            let _: () = msg_send![
              &*turn,
              performSelector: sel!(resize:),
              withObject: Option::<&AnyObject>::None,
              afterDelay: 0.0f64,
            ];
          }
          asked = Some(Instant::now());
        }
        if resized.is_none() && RESIZED.get() {
          resized = Some(Instant::now());
        }
        if resized.is_some_and(|at: Instant| at.elapsed() > Duration::from_millis(400)) {
          assert_eq!(
            frames(),
            (content(), false),
            "the last size is drawn once the transaction ended"
          );
          WINDOW.get().expect("the root stored its window").close();
        }
      })
      .run();
    nudged.join().expect("the nudging thread does not panic");
  }
}
