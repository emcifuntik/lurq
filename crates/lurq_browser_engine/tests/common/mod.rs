#![allow(dead_code)]

use std::{
  io::{Read, Write},
  net::TcpListener,
  path::PathBuf,
  sync::{
    Arc, Mutex,
    atomic::{AtomicU32, Ordering},
    mpsc,
  },
  time::{Duration, Instant},
};

use lurq_browser_engine::{
  Button, Engine, EngineOptions, Frame, FrameSink, Input, Key, Life, Modifiers, Mouse, Page, PageEvent, PageOptions,
  Request,
};
use serde_json::Value;
use windows::{
  Win32::{
    Foundation::{CloseHandle, HMODULE, HWND, LPARAM, RECT},
    System::{
      Diagnostics::{
        Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS},
        ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
      },
      LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
        GetModuleHandleExW,
      },
    },
    UI::WindowsAndMessaging::{
      EnumWindows, GetClassNameW, GetLayeredWindowAttributes, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    },
  },
  core::{BOOL, PCWSTR},
};

pub struct Nowhere;

impl FrameSink for Nowhere {
  fn size(&self) -> Option<(u32, u32)> {
    None
  }

  fn scale(&self) -> f64 {
    1.0
  }

  fn adapter(&self) -> Option<(u32, i32)> {
    None
  }

  fn show(&self, _frame: Frame) {}
}

/// A site that sets a cookie that lasts and is hidden from scripts, and one for the session.
pub fn site() -> String {
  site_with(&[])
}

/// The same with pages of its own, by their paths.
pub fn site_with(pages: &'static [(&'static str, &'static str)]) -> String {
  let listener = TcpListener::bind("127.0.0.1:0").unwrap();
  let address = format!("http://{}/", listener.local_addr().unwrap());
  std::thread::spawn(move || {
    for stream in listener.incoming().flatten() {
      std::thread::spawn(move || {
        let mut stream = stream;
        let mut asked = [0; 4096];
        let read = stream.read(&mut asked).unwrap_or(0);
        if asked[..read].starts_with(b"GET /file ") {
          let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=notes.bin\r\n\
             Content-Length: 5\r\nConnection: close\r\n\r\nbytes"
          );
          return;
        }
        let path = String::from_utf8_lossy(&asked[..read])
          .split([' ', '?'])
          .nth(1)
          .unwrap_or_default()
          .to_owned();
        let method = asked.split(|byte| *byte == b' ').next().unwrap_or_default();
        if path == "/method" {
          let method = String::from_utf8_lossy(method);
          let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{method}",
            method.len()
          );
          return;
        }
        // "/after-700" answers so many milliseconds late.
        if let Some(late) = path.strip_prefix("/after-").and_then(|late| late.parse().ok()) {
          std::thread::sleep(Duration::from_millis(late));
        }
        let body = pages.iter().find(|(at, _)| *at == path).map_or("ok", |(_, body)| *body);
        // "person:word"
        if path == "/secret" && !String::from_utf8_lossy(&asked[..read]).contains("Basic cGVyc29uOndvcmQ=") {
          let _ = write!(
            stream,
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"Staff\"\r\nContent-Type: text/html\r\n\
             Content-Length: 2\r\nConnection: close\r\n\r\nno"
          );
          return;
        }
        let sets = if asked[..read].starts_with(b"GET /in ") {
          "Set-Cookie: lasts=yes; Max-Age=86400; HttpOnly\r\nSet-Cookie: session=yes\r\n"
        } else {
          ""
        };
        let _ = write!(
          stream,
          "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n{sets}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
          body.len()
        );
      });
    }
  });
  address
}

pub fn start(folder: &Folder) -> Engine {
  Engine::start(EngineOptions {
    folder: folder.0.clone(),
    ..Default::default()
  })
  .unwrap()
}

pub fn open_with(engine: &Engine, address: &str, options: PageOptions) -> (Page, mpsc::Receiver<PageEvent>) {
  open_on(engine, address, options, Arc::new(Nowhere))
}

pub fn open_on(
  engine: &Engine,
  address: &str,
  options: PageOptions,
  sink: Arc<dyn FrameSink>,
) -> (Page, mpsc::Receiver<PageEvent>) {
  let (told, heard) = mpsc::channel();
  let page = engine.open(address, options, sink, move |event| drop(told.send(event)));
  loaded(&heard);
  (page, heard)
}

pub fn mouse(page: &Page, (x, y): (i32, i32), held: Option<Button>, what: Mouse) {
  page.input(Input::Mouse {
    x,
    y,
    held,
    modifiers: Modifiers::default(),
    what,
  });
}

pub fn press_with(page: &Page, at: (i32, i32), button: Button) {
  mouse(page, at, None, Mouse::Move);
  mouse(page, at, Some(button), Mouse::Down { button, double: false });
  mouse(page, at, None, Mouse::Up { button });
}

/// A page just begun takes a moment to be led the pointer, and a frame of another process more.
pub fn press_until<T>(page: &Page, (x, y): (i32, i32), came: impl Fn() -> Option<T>) -> T {
  let pressed = std::iter::repeat_with(|| {
    press_with(page, (x, y), Button::Left);
    came()
  });
  pressed.take(20).flatten().next().expect("nothing came of a press")
}

pub fn loaded(heard: &mpsc::Receiver<PageEvent>) {
  loop {
    match heard.recv_timeout(Duration::from_secs(15)).unwrap() {
      PageEvent::Loading(false) => return,
      PageEvent::Life(Life::Failed(why)) => panic!("{why}"),
      _ => {}
    }
  }
}

pub fn eval(page: &Page, script: &str) -> Value {
  page.eval(script).wait().unwrap()
}

pub struct Folder(pub PathBuf);

impl Folder {
  pub fn new(name: &str) -> Self {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
      unsafe { AddVectoredExceptionHandler(0, Some(died)) };
    });
    Self(std::env::temp_dir().join(format!("lurq-browser-test-{name}-{}", std::process::id())))
  }
}

/// A test program that dies says nothing of where, and there are machines nobody can look at.
unsafe extern "system" fn died(told: *mut EXCEPTION_POINTERS) -> i32 {
  static TOLD: AtomicU32 = AtomicU32::new(0);
  let record = unsafe { &*(*told).ExceptionRecord };
  // An access violation, and one that crossed a callback of the system's.
  if [0xc000_0005_u32, 0xc000_041d].contains(&(record.ExceptionCode.0 as u32))
    && TOLD.fetch_add(1, Ordering::Relaxed) < 3
  {
    let (at, mut module, mut name) = (record.ExceptionAddress as usize, HMODULE::default(), [0; 260]);
    let from = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    let length = unsafe {
      let _ = GetModuleHandleExW(from, PCWSTR(at as _), &mut module);
      GetModuleFileNameW(Some(module), &mut name)
    } as usize;
    let said = format!(
      "{:x} at {}+{:x}, of {:x?}, on the thread {:?}\n{}\n",
      record.ExceptionCode.0,
      String::from_utf16_lossy(&name[..length]),
      at.wrapping_sub(module.0 as usize),
      &record.ExceptionInformation[..2],
      std::thread::current().name(),
      std::backtrace::Backtrace::force_capture(),
    );
    // Not by `eprintln`, which a test keeps to itself until it is over.
    let _ = std::io::stderr().write_all(said.as_bytes());
  }
  0
}

impl Drop for Folder {
  fn drop(&mut self) {
    // The browser holds the folder after it is closed, for some seconds on a machine that is busy. One that never lets
    // go of it has not ended.
    let from = Instant::now();
    while self.0.exists() && std::fs::remove_dir_all(&self.0).is_err() {
      if from.elapsed() > Duration::from_secs(60) {
        assert!(std::thread::panicking(), "the browser lives on in {:?}", self.0);
        return;
      }
      std::thread::sleep(Duration::from_millis(100));
    }
  }
}

pub fn answering(answer: impl Fn(Request) + Send + Sync + 'static) -> PageOptions {
  PageOptions {
    on_request: Arc::new(move |request| {
      answer(request);
      None
    }),
    ..Default::default()
  }
}

pub fn within(limit: u64, what: impl Fn() -> bool) -> bool {
  let from = Instant::now();
  while from.elapsed() < Duration::from_millis(limit) {
    if what() {
      return true;
    }
    std::thread::sleep(Duration::from_millis(20));
  }
  false
}

/// Ends the browser that has the folder, as a crash of it would.
pub fn kill_browser(folder: &Folder) {
  kill(folder, &format!("$_.ParentProcessId -eq {}", std::process::id()));
}

/// The one that draws for all its pages.
pub fn kill_gpu_process(folder: &Folder) {
  kill(folder, "$_.CommandLine -like '*--type=gpu-process*'");
}

/// All it has but itself: the pages', and what draws and loads for them.
pub fn kill_its_children(folder: &Folder) {
  kill(
    folder,
    "$_.CommandLine -like '*--type=*' -and $_.CommandLine -notlike '*crashpad*'",
  );
}

fn kill(folder: &Folder, which: &str) {
  let name = folder.0.file_name().unwrap().to_str().unwrap();
  let kill = format!(
    "$all = Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\"; \
     $all | Where-Object {{ $_.CommandLine -like '*{name}*' -and {which} }} | \
     ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force; 'ended' }}"
  );
  let said = std::process::Command::new("powershell")
    .args(["-NoProfile", "-Command", &kill])
    .output()
    .unwrap();
  let said = String::from_utf8_lossy(&said.stdout).into_owned();
  assert!(
    said.lines().count() > 0 && said.lines().all(|line| line.trim() == "ended"),
    "{said}"
  );
}

/// Whether a browser this program started has the window.
fn is_ours(window: HWND) -> bool {
  let mut process = 0;
  unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
  let mut is = false;
  unsafe {
    let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap();
    let mut one = PROCESSENTRY32W {
      dwSize: size_of::<PROCESSENTRY32W>() as u32,
      ..Default::default()
    };
    let mut more = Process32FirstW(all, &mut one);
    while more.is_ok() {
      is |= one.th32ProcessID == process && one.th32ParentProcessID == std::process::id();
      more = Process32NextW(all, &mut one);
    }
    let _ = CloseHandle(all);
  }
  is
}

/// The windows this program's browsers have on the screen, by where each is. Every page has one besides that is wholly
/// transparent.
pub fn drawn_by_the_system() -> Vec<(isize, RECT)> {
  unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
    unsafe {
      let mut class = [0; 64];
      let length = GetClassNameW(window, &mut class) as usize;
      let (mut at, mut alpha) = (RECT::default(), 255);
      let of = String::from_utf16_lossy(&class[..length]);
      if of.starts_with("Chrome_WidgetWin")
        && IsWindowVisible(window).as_bool()
        && !(GetLayeredWindowAttributes(window, None, Some(&mut alpha), None).is_ok() && alpha == 0)
        && GetWindowRect(window, &mut at).is_ok()
        && is_ours(window)
      {
        (*(found.0 as *mut Vec<(isize, RECT)>)).push((window.0 as isize, at));
      }
    }
    true.into()
  }
  let mut found = Vec::new();
  let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut found as isize)) };
  found
}

pub fn key(page: &Page, key: &str, code: &str, ctrl: bool) {
  for down in [true, false] {
    page.input(Input::Key(Key {
      key: key.into(),
      code: code.into(),
      down,
      modifiers: Modifiers {
        ctrl,
        ..Default::default()
      },
    }));
  }
}

/// A page shown at a place on the screen, at a scale.
pub struct Placed(pub Mutex<(i32, i32)>, pub f64);

impl FrameSink for Placed {
  fn size(&self) -> Option<(u32, u32)> {
    Some((1280, 720))
  }

  fn scale(&self) -> f64 {
    self.1
  }

  fn adapter(&self) -> Option<(u32, i32)> {
    None
  }

  fn show(&self, _frame: Frame) {}

  fn place(&self) -> Option<(i32, i32)> {
    Some(*self.0.lock().unwrap())
  }
}

/// As on a screen of 150%.
pub fn open_scaled(engine: &Engine, address: &str, options: PageOptions) -> (Page, mpsc::Receiver<PageEvent>) {
  let (page, events) = open_on(engine, address, options, Arc::new(Placed(Mutex::new((0, 0)), 1.5)));
  page.look();
  assert!(within(3000, || eval(&page, "devicePixelRatio") == 1.5));
  (page, events)
}
