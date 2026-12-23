//! How long an input takes to reach the screen on macOS, and how evenly the frames come: the UI thread against
//! lurq's render thread (`LURQ_RENDER_THREAD=0`).
//!
//! A thread of the probe's sends "inputs", each the time it was sent at, and the page shows the newest. The probe
//! puts itself before `-[CAMetalLayer nextDrawable]`, notes which inputs the frame's page was built with, and asks
//! each drawable when the display showed it (`presentedTime`). An input's latency runs from its sending to the first
//! frame on the display that was built with it, so the time it waited for a busy UI thread is in it.
//!
//! - `scroll`: an input every 4 ms or so, as a trackpad gives them: a frame is wanted at every refresh.
//! - `type`: an input every 60 to 140 ms: each finds the window at rest.
//!
//! `--rows N` is how many lines of text the page has, all of which change with every input (default 40).
//! The window stays over the others, for one that is covered is given no frames. Keep the machine quiet.
//!
//! cargo run -p lurq --release --example input_to_display_probe --features winit,wgpu -- scroll 8

#[cfg(not(target_os = "macos"))]
fn main() {
  eprintln!("this probe asks macOS's drawables when the display showed them");
}

#[cfg(target_os = "macos")]
fn main() {
  probe::main();
}

#[cfg(target_os = "macos")]
mod probe {
  use std::{
    ffi::c_void,
    sync::{
      Mutex, OnceLock,
      atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
  };

  use block2::RcBlock;
  use lurq::{
    app::{
      App, Tree,
      component::Component,
      ctx::{Ctx, Timeout},
      wgpu_render::WgpuRenderEngine,
      winit_shell::WinitWindow,
    },
    components::{Column, Text},
    node::Element,
  };
  use objc2::{
    msg_send,
    runtime::{AnyClass, AnyObject, Imp, Sel},
    sel,
  };

  #[link(name = "QuartzCore", kind = "framework")]
  unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
  }

  /// Seconds on the clock `presentedTime` is told in.
  fn now() -> f64 {
    // SAFETY: takes nothing and may be called from any thread.
    unsafe { CACurrentMediaTime() }
  }

  /// When each input was sent, in order.
  static INPUTS: Mutex<Vec<f64>> = Mutex::new(Vec::new());
  /// How many of them the page was last built with, and when it was built.
  static BUILT: AtomicUsize = AtomicUsize::new(0);
  static BUILT_AT: AtomicU64 = AtomicU64::new(0);
  /// The layer of the window measured: the first that asked for a drawable.
  static LAYER: AtomicUsize = AtomicUsize::new(0);
  static FRAMES: Mutex<Vec<Frame>> = Mutex::new(Vec::new());
  static NEXT_DRAWABLE: OnceLock<Imp> = OnceLock::new();

  #[derive(Clone, Copy, Debug)]
  struct Frame {
    /// The inputs it was built with.
    inputs: usize,
    built: f64,
    /// When the drawable was asked for and when it came.
    asked: f64,
    acquired: f64,
    /// When the system said it was shown, and when it was: 0 for one never shown.
    told: f64,
    shown: f64,
  }

  extern "C-unwind" fn next_drawable(layer: *mut AnyObject, sel: Sel) -> *mut AnyObject {
    let original = NEXT_DRAWABLE.get().expect("put in place after the original was kept");
    // SAFETY: `original` is `-[CAMetalLayer nextDrawable]`, of this signature.
    let original: extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject =
      unsafe { std::mem::transmute(*original) };
    let measured = LAYER
      .compare_exchange(0, layer as usize, Ordering::Relaxed, Ordering::Relaxed)
      .map_or_else(|first| first == layer as usize, |_| true);
    let asked = now();
    let drawable = original(layer, sel);
    if !measured || drawable.is_null() {
      return drawable;
    }
    let frame = Frame {
      inputs: BUILT.load(Ordering::Acquire),
      built: f64::from_bits(BUILT_AT.load(Ordering::Acquire)),
      asked,
      acquired: now(),
      told: 0.0,
      shown: 0.0,
    };
    let index = {
      let mut frames = FRAMES.lock().unwrap();
      frames.push(frame);
      frames.len() - 1
    };
    let handler = RcBlock::new(move |drawable: *mut AnyObject| {
      let told = now();
      // SAFETY: the system gives the handler the drawable it was added to.
      let shown = unsafe { msg_send![drawable, presentedTime] };
      FRAMES.lock().unwrap()[index] = Frame { told, shown, ..frame };
    });
    // SAFETY: the drawable is live, and copies the block.
    let _: () = unsafe { msg_send![drawable, addPresentedHandler: &*handler] };
    drawable
  }

  fn watch_drawables() {
    let class = AnyClass::get(c"CAMetalLayer").expect("QuartzCore is linked");
    let method = class.instance_method(sel!(nextDrawable)).expect("the layer has it");
    let _ = NEXT_DRAWABLE.set(method.implementation());
    // SAFETY: of the same signature, and it calls the one it replaces.
    unsafe {
      let ours: extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject = next_drawable;
      method.set_implementation(std::mem::transmute::<*const c_void, Imp>(ours as *const c_void));
    }
  }

  #[derive(Clone, Copy, Debug, PartialEq, lurq::DevtoolsInspectable)]
  struct Options {
    typing: bool,
    seconds: u64,
    rows: usize,
    windows: usize,
    first: bool,
  }

  struct Page {
    newest: lurq::core::Signal<u64>,
    _close: Option<Timeout>,
  }

  impl Component for Page {
    type Props = Options;

    fn create(ctx: &mut Ctx) -> Self {
      let options = *ctx.props::<Options>();
      let newest = ctx.signal(0u64);
      let close = options.first.then(|| {
        let window = ctx.window();
        let close = ctx.create_timeout(Duration::from_secs(options.seconds), move || window.close());
        close.start();
        close
      });
      let sent = newest.clone();
      std::thread::spawn(move || {
        // A fixed seed: every run is sent the same inputs.
        let mut random = 0x9e37_79b9_7f4a_7c15_u64;
        std::thread::sleep(Duration::from_millis(700));
        loop {
          random ^= random << 13;
          random ^= random >> 7;
          random ^= random << 17;
          let wait = if options.typing {
            60_000 + random % 80_000
          } else {
            3_000 + random % 2_000
          };
          std::thread::sleep(Duration::from_micros(wait));
          let count = if options.first {
            let mut inputs = INPUTS.lock().unwrap();
            inputs.push(now());
            inputs.len()
          } else {
            0
          };
          sent.set(count as u64);
        }
      });
      Self { newest, _close: close }
    }

    fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
      let options = *ctx.props::<Options>();
      let newest = self.newest.get();
      if options.first {
        BUILT_AT.store(now().to_bits(), Ordering::Release);
        BUILT.store(newest as usize, Ordering::Release);
      }
      let mut page = Column::new().spacing(2.0);
      for row in 0..options.rows {
        page = page.child(Text::new(&format!(
          "Line {row}: input {} has reached the page",
          newest + row as u64
        )));
      }
      page
    }
  }

  pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |name: &str| {
      let at = args.iter().position(|arg| arg == name)?;
      args.get(at + 1)?.parse::<usize>().ok()
    };
    let options = Options {
      typing: match args.first().map(String::as_str) {
        Some("type") => true,
        Some("scroll") | None => false,
        Some(other) => panic!("unknown mode {other}: use scroll or type"),
      },
      seconds: args.get(1).and_then(|value| value.parse().ok()).unwrap_or(8),
      rows: number("--rows").unwrap_or(40),
      windows: number("--windows").unwrap_or(1),
      first: true,
    };
    watch_drawables();

    let mut app = App::new();
    let mut tree = Tree::new();
    tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
    tree.mount_root::<Page>(&mut app, options);
    WinitWindow::new(app, tree)
      .with_size(640, 800)
      .with_position(120, 80)
      .with_start_without_focus(true)
      // A window under others is given no frames.
      .with_always_on_top(true)
      .with_title("lurq input to display")
      .run();
    report(options);
  }

  fn report(options: Options) {
    let inputs = INPUTS.lock().unwrap();
    let mut frames: Vec<Frame> = FRAMES
      .lock()
      .unwrap()
      .iter()
      .copied()
      .filter(|frame| frame.shown > 0.0)
      .collect();
    frames.sort_by(|a, b| a.shown.total_cmp(&b.shown));
    // The first second makes the device, the pipelines and the glyphs.
    let from = inputs.first().copied().unwrap_or(0.0) + 1.0;
    let mut seen = frames
      .iter()
      .filter(|frame| frame.built < from)
      .map(|frame| frame.inputs)
      .max()
      .unwrap_or(0);
    frames.retain(|frame| frame.built >= from);
    let mut latencies = Vec::new();
    for frame in &frames {
      for sent in &inputs[seen.min(frame.inputs)..frame.inputs] {
        latencies.push((frame.shown - sent) * 1000.0);
      }
      seen = seen.max(frame.inputs);
    }
    let of = |values: Vec<f64>| Spread::of(values);
    println!(
      "{} rows {} | inputs {} shown in {} frames",
      if options.typing { "type" } else { "scroll" },
      options.rows,
      latencies.len(),
      frames.len(),
    );
    println!("  input to display   {}", of(latencies));
    println!(
      "  built to display   {}",
      of(frames.iter().map(|f| (f.shown - f.built) * 1000.0).collect())
    );
    println!(
      "  built to acquire   {}",
      of(frames.iter().map(|f| (f.asked - f.built) * 1000.0).collect())
    );
    println!(
      "  wait for drawable  {}",
      of(frames.iter().map(|f| (f.acquired - f.asked) * 1000.0).collect())
    );
    println!(
      "  shown to told      {}",
      of(frames.iter().map(|f| (f.told - f.shown) * 1000.0).collect())
    );
    if !options.typing {
      let refresh = frames
        .windows(2)
        .map(|pair| pair[1].shown - pair[0].shown)
        .fold(f64::MAX, f64::min);
      let missed: f64 = frames
        .windows(2)
        .map(|pair| ((pair[1].shown - pair[0].shown) / refresh).round() - 1.0)
        .sum();
      println!("  refreshes missed   {missed} in {} frames", frames.len());
    }
    println!(
      "  between frames     {}",
      of(
        frames
          .windows(2)
          .map(|pair| (pair[1].shown - pair[0].shown) * 1000.0)
          .collect()
      )
    );
  }

  struct Spread(Vec<f64>);

  impl Spread {
    fn of(mut values: Vec<f64>) -> Self {
      values.sort_by(f64::total_cmp);
      Self(values)
    }
  }

  impl std::fmt::Display for Spread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
      let Some(last) = self.0.len().checked_sub(1) else {
        return f.write_str("none");
      };
      let at = |part: f64| self.0[(last as f64 * part) as usize];
      write!(
        f,
        "p5 {:6.2}  p50 {:6.2}  p95 {:6.2}  p99 {:6.2}  max {:6.2} ms",
        at(0.05),
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
      )
    }
  }
}
