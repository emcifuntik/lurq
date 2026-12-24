//! Needs the machine's WebView2. No window is opened.
#![cfg(windows)]

mod common;

use std::{
  collections::VecDeque,
  os::windows::io::AsRawHandle,
  sync::{Arc, Mutex, mpsc},
  time::{Duration, Instant},
};

use common::{Folder, kill_browser, kill_gpu_process, kill_its_children};
use lurq_browser_engine::{
  Button, Engine, Frame, FrameSink, Input, Key, Lease, Life, Modifiers, Mouse, Page, PageEvent, PageOptions,
};
use serde_json::json;
use windows::{
  Win32::{
    Foundation::{HANDLE, HMODULE},
    Graphics::{
      Direct3D::D3D_DRIVER_TYPE_HARDWARE,
      Direct3D11::*,
      Dxgi::{
        Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
        IDXGIDevice,
      },
    },
  },
  core::Interface,
};

struct Shared {
  size: Mutex<(u32, u32)>,
  adapter: (u32, i32),
  device: ID3D11Device,
  context: ID3D11DeviceContext,
  opened: Mutex<Opened>,
  /// The newest is last; as many are held as `held` says.
  shown: Mutex<VecDeque<Shown>>,
  held: Mutex<usize>,
}

#[derive(Clone, Default)]
struct Opened {
  textures: Vec<ID3D11Texture2D>,
  fence: Option<ID3D11Fence>,
  sets: u32,
}

#[derive(Clone)]
struct Shown {
  texture: ID3D11Texture2D,
  fence: ID3D11Fence,
  ready: u64,
  size: (u32, u32),
  _lease: Arc<Lease>,
}

struct Sink(Arc<Shared>);

const UNSEEN: (u32, u32) = (0, 0);

impl Shared {
  fn new(size: (u32, u32)) -> Arc<Self> {
    unsafe {
      let (mut device, mut context) = (None, None);
      D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        Some(&mut context),
      )
      .unwrap();
      let device: ID3D11Device = device.unwrap();
      let luid = device
        .cast::<IDXGIDevice>()
        .unwrap()
        .GetAdapter()
        .unwrap()
        .GetDesc()
        .unwrap()
        .AdapterLuid;
      let context = context.unwrap();
      let _ = context
        .cast::<ID3D11Multithread>()
        .unwrap()
        .SetMultithreadProtected(true);
      Arc::new(Self {
        size: Mutex::new(size),
        adapter: (luid.LowPart, luid.HighPart),
        device,
        context,
        opened: Mutex::default(),
        shown: Mutex::default(),
        held: Mutex::new(1),
      })
    }
  }

  fn newest(&self) -> Option<Shown> {
    let shown = self.shown.lock().unwrap().back().cloned()?;
    (unsafe { shown.fence.GetCompletedValue() } >= shown.ready).then_some(shown)
  }

  /// Colors of the frame at the points, red first, read in one copy.
  fn colors(&self, frame: &Shown, points: &[(u32, u32)]) -> Vec<[u8; 3]> {
    unsafe {
      let mut staging = None;
      let like = D3D11_TEXTURE2D_DESC {
        Width: points.len() as u32,
        Height: 1,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_STAGING,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        ..Default::default()
      };
      self.device.CreateTexture2D(&like, None, Some(&mut staging)).unwrap();
      let staging = staging.unwrap();
      for (index, (x, y)) in points.iter().enumerate() {
        let part = D3D11_BOX {
          left: *x,
          top: *y,
          front: 0,
          right: x + 1,
          bottom: y + 1,
          back: 1,
        };
        self
          .context
          .CopySubresourceRegion(&staging, 0, index as u32, 0, 0, &frame.texture, 0, Some(&part));
      }
      let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
      self
        .context
        .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
        .unwrap();
      let bytes = std::slice::from_raw_parts(mapped.pData.cast::<[u8; 4]>(), points.len()).to_vec();
      self.context.Unmap(&staging, 0);
      bytes
        .into_iter()
        .map(|[blue, green, red, _]| [red, green, blue])
        .collect()
    }
  }

  fn pixel(&self, x: u32, y: u32) -> Option<[u8; 3]> {
    // Copying from outside a texture loses the device.
    let frame = self.newest().filter(|frame| x < frame.size.0 && y < frame.size.1)?;
    Some(self.colors(&frame, &[(x, y)])[0])
  }

  fn wait_for(&self, at: (u32, u32), wanted: [u8; 3], within: Duration) -> Duration {
    let from = Instant::now();
    let mut last = None;
    while from.elapsed() < within {
      last = self.pixel(at.0, at.1);
      if last.is_some_and(|color| color.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 2)) {
        return from.elapsed();
      }
      std::thread::sleep(Duration::from_micros(200));
    }
    panic!("the pixel at {at:?} is {last:?}, not {wanted:?}, after {within:?}");
  }
}

impl FrameSink for Sink {
  fn size(&self) -> Option<(u32, u32)> {
    Some(*self.0.size.lock().unwrap()).filter(|size| *size != UNSEEN)
  }

  fn scale(&self) -> f64 {
    1.0
  }

  fn adapter(&self) -> Option<(u32, i32)> {
    Some(self.0.adapter)
  }

  fn show(&self, frame: Frame) {
    let mut opened = self.0.opened.lock().unwrap();
    if let Some(given) = frame.textures {
      let (first, fifth) = (
        self.0.device.cast::<ID3D11Device1>().unwrap(),
        self.0.device.cast::<ID3D11Device5>().unwrap(),
      );
      let mut fence = None;
      unsafe {
        opened.textures = given
          .textures
          .iter()
          .map(|handle| first.OpenSharedResource1(HANDLE(handle.as_raw_handle())).unwrap())
          .collect();
        fifth
          .OpenSharedFence(HANDLE(given.fence.as_raw_handle()), &mut fence)
          .unwrap();
      }
      opened.fence = fence;
      opened.sets += 1;
    }
    let shown = Shown {
      texture: opened.textures[frame.texture].clone(),
      fence: opened.fence.clone().unwrap(),
      ready: frame.ready,
      size: frame.size,
      _lease: Arc::new(frame.lease),
    };
    drop(opened);
    let mut all = self.0.shown.lock().unwrap();
    all.push_back(shown);
    let held = *self.0.held.lock().unwrap();
    while all.len() > held {
      all.pop_front();
    }
  }
}

const PAGE: &str = "data:text/html,<body style='margin:0;height:4000px;background:rgb(200,0,0)'><input id=i \
  style='position:fixed;top:300px;left:10px'><script>onmousedown=()=>document.body.style.background='rgb(0,200,0)';\
  onmouseup=()=>document.body.style.background='rgb(200,0,0)';i.oninput=()=>document.title=i.value</script>";

struct Open {
  shared: Arc<Shared>,
  page: Page,
  events: mpsc::Receiver<PageEvent>,
  _engine: Engine,
  folder: Folder,
}

fn open(name: &str, address: &str) -> Open {
  open_sized(name, address, (640, 480))
}

fn open_sized(name: &str, address: &str, size: (u32, u32)) -> Open {
  open_with(name, address, size, PageOptions::default())
}

fn open_with(name: &str, address: &str, size: (u32, u32), options: PageOptions) -> Open {
  let folder = Folder::new(name);
  let engine = common::start(&folder);
  let shared = Shared::new(size);
  let (told, events) = mpsc::channel();
  let page = engine.open(address, options, Arc::new(Sink(Arc::clone(&shared))), move |event| {
    drop(told.send(event))
  });
  let open = Open {
    shared,
    page,
    events,
    _engine: engine,
    folder,
  };
  open.until(|event| *event == PageEvent::Loading(false));
  open
}

impl Open {
  fn until_drawn(&self) {
    let from = Instant::now();
    while self.shared.newest().is_none() {
      assert!(from.elapsed() < Duration::from_secs(5), "nothing is drawn");
      std::thread::sleep(Duration::from_millis(1));
    }
  }

  fn until(&self, wanted: impl Fn(&PageEvent) -> bool) -> PageEvent {
    let mut heard = Vec::new();
    loop {
      match self.events.recv_timeout(Duration::from_secs(15)) {
        Ok(event) if wanted(&event) => return event,
        Ok(PageEvent::Life(Life::Failed(why))) => panic!("{why}"),
        Ok(event) => heard.push(event),
        Err(_) => panic!("not told; heard {heard:?}"),
      }
    }
  }

  fn mouse(&self, x: i32, y: i32, held: Option<Button>, what: Mouse) {
    self.page.input(Input::Mouse {
      x,
      y,
      held,
      modifiers: Modifiers::default(),
      what,
    });
  }

  /// How long the page took to turn green.
  fn press(&self, at: (u32, u32)) -> Duration {
    let (x, y) = (at.0 as i32, at.1 as i32);
    let down = Mouse::Down {
      button: Button::Left,
      double: false,
    };
    self.mouse(x, y, None, Mouse::Move);
    self.mouse(x, y, Some(Button::Left), down);
    let took = self.shared.wait_for(at, GREEN, Duration::from_secs(2));
    self.mouse(x, y, None, Mouse::Up { button: Button::Left });
    self.shared.wait_for(at, RED, Duration::from_secs(2));
    took
  }

  fn eval(&self, script: &str) -> serde_json::Value {
    self
      .page
      .cdp(
        "Runtime.evaluate",
        json!({ "expression": script, "returnByValue": true }),
      )
      .wait()
      .unwrap()["result"]["value"]
      .clone()
  }
}

const RED: [u8; 3] = [200, 0, 0];
const GREEN: [u8; 3] = [0, 200, 0];

#[test]
fn a_page_is_drawn_takes_input_and_is_driven() {
  let open = open("input", PAGE);
  open.shared.wait_for((320, 100), RED, Duration::from_secs(5));

  open.press((320, 100));

  open.eval("i.focus()");
  for (key, code) in [("П", "KeyG"), ("і", "KeyS")] {
    for down in [true, false] {
      open.page.input(Input::Key(Key {
        key: key.into(),
        code: code.into(),
        down,
        modifiers: Modifiers::default(),
      }));
    }
  }
  open.page.input(Input::Composition("に".into()));
  open.page.input(Input::Text("日本".into()));
  open.until(|event| *event == PageEvent::Title("Пі日本".into()));

  open.mouse(320, 100, None, Mouse::Wheel { x: 0, y: -240 });
  let from = Instant::now();
  while open.eval("scrollY").as_f64().unwrap() < 100.0 {
    assert!(from.elapsed() < Duration::from_secs(3), "the wheel scrolled nothing");
  }
}

#[test]
fn the_keys_edit_as_in_a_browser() {
  let open = open("edit", PAGE);
  open.eval("i.value='one two'; i.focus()");
  let ctrl = Modifiers {
    ctrl: true,
    ..Default::default()
  };
  let press = |key: &str, code: &str, modifiers| {
    for down in [true, false] {
      open.page.input(Input::Key(Key {
        key: key.into(),
        code: code.into(),
        down,
        modifiers,
      }));
    }
    std::thread::sleep(Duration::from_millis(50));
    open.eval("[i.value, i.selectionStart, i.selectionEnd].join()")
  };
  let plain = Modifiers::default();
  assert_eq!(press("End", "End", plain), "one two,7,7");
  assert_eq!(press("Backspace", "Backspace", plain), "one tw,6,6");
  assert_eq!(press("a", "KeyA", ctrl), "one tw,0,6");
  assert_eq!(press("Delete", "Delete", plain), ",0,0");
}

#[test]
fn a_page_follows_the_size_of_its_box() {
  let open = open("size", PAGE);
  open.shared.wait_for((600, 470), RED, Duration::from_secs(5));
  *open.shared.size.lock().unwrap() = (900, 700);
  open.page.look();
  let took = open.shared.wait_for((860, 690), RED, Duration::from_secs(3));
  println!("a new size is drawn in {took:?}");
  assert_eq!(
    open.eval("[innerWidth, innerHeight, devicePixelRatio].join()"),
    "900,700,1"
  );
}

#[test]
fn a_page_seen_again_is_drawn_as_it_is_now() {
  let open = open("seen", PAGE);
  open.shared.wait_for((600, 470), RED, Duration::from_secs(5));
  let see = |size| {
    *open.shared.size.lock().unwrap() = size;
    open.page.look();
  };
  see(UNSEEN);
  std::thread::sleep(Duration::from_millis(500));
  let before = open.page.frame_stats();
  open.eval("document.body.style.background = 'rgb(0,200,0)'");
  std::thread::sleep(Duration::from_millis(300));
  assert_eq!(open.page.frame_stats(), before);
  see((640, 480));
  let took = open.shared.wait_for((600, 470), GREEN, Duration::from_secs(3));
  println!("a page seen again is drawn in {took:?}");
}

#[test]
fn a_page_that_fell_is_drawn_again() {
  let open = open("fell", PAGE);
  let green = || {
    open.eval("document.body.style.background = 'rgb(0,200,0)'");
    open.shared.wait_for((600, 470), GREEN, Duration::from_secs(5));
  };
  green();
  let _ = open.page.cdp("Page.crash", json!({})).wait();
  let took = open.shared.wait_for((600, 470), RED, Duration::from_secs(5));
  println!("a page that crashed is drawn again in {took:?}");
  green();
  kill_browser(&open.folder);
  let took = open.shared.wait_for((600, 470), RED, Duration::from_secs(8));
  println!("a page whose browser was killed is drawn again in {took:?}");
}

#[test]
fn a_page_outlives_the_process_that_draws_it() {
  let open = open("gpu", PAGE);
  open.shared.wait_for((600, 470), RED, Duration::from_secs(5));
  for kill in [kill_gpu_process, kill_its_children] {
    kill(&open.folder);
    for (name, color) in [("rgb(0,200,0)", GREEN), ("rgb(200,0,0)", RED)] {
      // What is asked as it falls is answered so, and right after there may be no body yet.
      let script = format!("document.body.style.background = '{name}'");
      let is_back = common::within(30_000, || open.page.eval(&script).wait().is_ok());
      assert!(is_back, "{:?}", open.events.try_iter().collect::<Vec<_>>());
      let took = open.shared.wait_for((600, 470), color, Duration::from_secs(15));
      println!("drawn again in {took:?}");
    }
    std::thread::sleep(Duration::from_millis(700));
    let still = open
      .shared
      .newest()
      .map(|frame| open.shared.colors(&frame, &[(600, 470)])[0]);
    assert_eq!(still, Some(RED));
  }
}

#[test]
fn a_page_has_the_background_and_the_frame_rate_it_is_given() {
  let options = PageOptions {
    background: [10, 20, 30],
    frame_rate: Some(30.0),
    ..Default::default()
  };
  let address = "data:text/html,<div id=d style='position:fixed;width:9px;height:9px;background:blue'></div><script>n=0;f=()=>{\
                 d.style.left=(n++%25500)+'px';requestAnimationFrame(f)};f()</script>";
  let open = open_with("options", address, (640, 480), options);
  open.shared.wait_for((320, 300), [10, 20, 30], Duration::from_secs(5));
  let before = open.page.frame_stats().shown;
  std::thread::sleep(Duration::from_secs(2));
  let rate = (open.page.frame_stats().shown - before) as f64 / 2.0;
  println!("asked for 30 frames a second, got {rate:.0}");
  assert!((20.0..=33.0).contains(&rate));
}

const SIZES: [(u32, u32); 3] = [(640, 480), (1920, 1080), (3840, 2160)];

#[test]
fn an_animation_keeps_the_pace_of_the_display() {
  // Every pixel changes in every frame.
  let address = "data:text/html,<body style='margin:0'><script>n=0;f=()=>{document.body.style.background=\
                 'rgb('+(n%25256)+',90,200)';n++;requestAnimationFrame(f)};f()</script>";
  for size in SIZES {
    let open = open_sized(&format!("pace-{}", size.0), address, size);
    std::thread::sleep(Duration::from_secs(1));
    let (before, drawn) = (open.page.frame_stats(), open.eval("n").as_f64().unwrap());
    let from = Instant::now();
    std::thread::sleep(Duration::from_secs(3));
    let (after, drew) = (open.page.frame_stats(), open.eval("n").as_f64().unwrap());
    let seconds = from.elapsed().as_secs_f64();
    let shown = (after.shown - before.shown) as f64 / seconds;
    println!(
      "{size:?} a second: the page drew {:.0}, the compositor gave {:.0}, shown {shown:.0}",
      (drew - drawn) / seconds,
      (after.captured - before.captured) as f64 / seconds,
    );
    // GitHub's machines have no graphics card.
    let least = if std::env::var_os("CI").is_some() { 25.0 } else { 50.0 };
    assert!(shown > least);
  }
}

#[test]
fn a_press_is_seen_soon_at_every_size() {
  for size in SIZES {
    let open = open_sized(&format!("press-{}", size.0), PAGE, size);
    let at = (size.0 / 2, size.1 / 2);
    open.shared.wait_for(at, RED, Duration::from_secs(5));
    let mut took: Vec<_> = (0..40)
      .map(|_| {
        std::thread::sleep(Duration::from_millis(37));
        open.press(at)
      })
      .collect();
    took.sort();
    println!(
      "{size:?} a press is seen in: median {:?}, 90% {:?}, worst {:?}",
      took[20], took[36], took[39]
    );
  }
}

#[test]
fn a_frame_is_whole_and_stays_while_it_is_held() {
  // Each frame has one color, and no two in a row have near ones.
  let address = "data:text/html,<body style='margin:0;overflow:hidden'><script>n=0;f=()=>{document.body.style.background=\
                 'rgb('+(n*83%25256)+','+(n*131%25256)+','+(n*197%25256)+')';n++;requestAnimationFrame(f)};f()</script>";
  let size = (3840, 2160);
  let open = open_sized("whole", address, size);
  open.until_drawn();
  let points: Vec<_> = [1, 3, 5, 7, 9]
    .iter()
    .flat_map(|part| {
      [
        (size.0 * part / 10, size.1 * part / 10),
        (size.0 * part / 10, size.1 * (10 - part) / 10),
      ]
    })
    .collect();
  let (mut colors, mut before) = (0, None);
  let from = Instant::now();
  while from.elapsed() < Duration::from_secs(4) {
    let Some(frame) = open.shared.newest() else { continue };
    let first = open.shared.colors(&frame, &points);
    assert!(
      first.iter().all(|color| *color == first[0]),
      "a frame of two: {first:?}"
    );
    std::thread::sleep(Duration::from_millis(9));
    assert_eq!(
      open.shared.colors(&frame, &points),
      first,
      "drawn over while it was held"
    );
    colors += u32::from(before.replace(first[0]) != Some(first[0]));
  }
  println!("{colors} frames looked at twice; {:?}", open.page.frame_stats());
  assert!(colors > 100);
}

#[test]
fn the_last_frame_comes_after_every_texture_was_held() {
  let open = open("held", PAGE);
  open.shared.wait_for((320, 100), RED, Duration::from_secs(5));
  *open.shared.held.lock().unwrap() = usize::MAX;
  for shade in 1..=12 {
    open.eval(&format!("document.body.style.background='rgb(0,0,{})'", shade * 10));
    std::thread::sleep(Duration::from_millis(30));
  }
  let held = open.shared.shown.lock().unwrap().len();
  *open.shared.held.lock().unwrap() = 1;
  let newest = open.shared.shown.lock().unwrap().pop_back();
  open.shared.shown.lock().unwrap().clear();
  drop(newest);
  let took = open.shared.wait_for((320, 100), [0, 0, 120], Duration::from_secs(2));
  println!("{held} were held; the last came {took:?} after they were given back");
}

#[test]
fn events_and_refusals_of_the_protocol_are_told() {
  let open = open("cdp", "about:blank");
  let (told, said) = mpsc::channel();
  open
    .page
    .on_cdp("Runtime.consoleAPICalled", move |event| drop(told.send(event)));
  open.page.cdp("Runtime.enable", json!({})).wait().unwrap();
  open.eval("console.log('hello')");
  let event = said.recv_timeout(Duration::from_secs(5)).unwrap();
  assert_eq!(event["args"][0]["value"], "hello");
  let refused = open.page.cdp("No.such", json!({})).wait().unwrap_err();
  assert!(
    matches!(&refused, lurq_browser_engine::Error::Refused(_)),
    "{refused:?}"
  );
  println!("refused with: {refused}");
}
