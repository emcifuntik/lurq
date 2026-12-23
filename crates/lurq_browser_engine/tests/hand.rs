//! Needs the machine's WebView2. A list the system draws is seen for a moment.
#![cfg(windows)]

mod common;

use std::{
  sync::{Arc, Mutex, mpsc},
  time::Duration,
};

use common::{Folder, answering, eval, mouse, open_on, open_with, press_with, site_with, start, within};
use lurq_browser_engine::{
  Button, Dragged, Engine, Finger, Frame, FrameSink, Input, Key, MenuFor, MenuItem, Modifiers, Mouse, Page, PageEvent,
  PageOptions, Request,
};
use serde_json::json;
use windows::{
  Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT},
    UI::{
      HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
      WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetCursorPos, GetLayeredWindowAttributes, GetWindowRect, IsWindowVisible,
      },
    },
  },
  core::BOOL,
};

struct Placed(Mutex<(i32, i32)>, f64);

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
fn open_scaled(engine: &Engine, address: &str, options: PageOptions) -> (Page, mpsc::Receiver<PageEvent>) {
  let (page, events) = open_on(engine, address, options, Arc::new(Placed(Mutex::new((0, 0)), 1.5)));
  page.look();
  assert!(within(3000, || eval(&page, "devicePixelRatio") == 1.5));
  (page, events)
}

/// The browser's windows on the screen, by where each is. Every page has one besides that is wholly transparent.
fn drawn_by_the_system() -> Vec<(isize, RECT)> {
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

fn key(page: &Page, key: &str, code: &str, ctrl: bool) {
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

#[test]
fn a_list_the_system_draws_is_where_the_page_is() {
  const LIST: &str = "<body style='margin:0'><select style='width:200px;height:30px'><option>a<option>b<option>c</select>\
     <script>moves = 0; addEventListener('mousemove', () => moves++)</script>";
  // Else Windows tells this program of a screen of fewer pixels.
  let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
  let (folder, address) = (Folder::new("list"), site_with(&[("/", LIST)]));
  let engine = start(&folder);
  let sink = Arc::new(Placed(Mutex::new((900, 700)), 1.0));
  let (page, _events) = open_on(&engine, &address, PageOptions::default(), Arc::clone(&sink) as _);
  let before: Vec<_> = drawn_by_the_system().into_iter().map(|(window, _)| window).collect();
  // Told by its width, for the pages of other tests have windows too.
  let new = || {
    drawn_by_the_system()
      .into_iter()
      .find(|(window, at)| !before.contains(window) && (190..=230).contains(&(at.right - at.left)))
  };
  // A press that comes late is one more list, so each is of one press, once the page hears the pointer.
  let hears = |x| {
    mouse(&page, (x, 15), None, Mouse::Move);
    eval(&page, "moves > 0") == true
  };
  assert!(within(6000, || hears(60) || hears(62)));
  let list = || {
    press_with(&page, (60, 15), Button::Left);
    // The browser soon puts another window in place of the first.
    let stays = || {
      new().filter(|(window, _)| {
        std::thread::sleep(Duration::from_millis(150));
        new().is_some_and(|(now, _)| now == *window)
      })
    };
    let found = std::cell::Cell::new(None);
    within(5000, || {
      found.set(stays());
      found.get().is_some()
    });
    found.get().expect("no list stays open")
  };
  let (_, at) = list();
  assert!(
    (at.left - 900).abs() <= 12 && (at.top - 730).abs() <= 24,
    "the list is at {at:?}"
  );
  // The window is taken elsewhere: the list does not stay behind.
  *sink.0.lock().unwrap() = (1200, 500);
  mouse(&page, (61, 15), None, Mouse::Move);
  assert!(within(2000, || new().is_none()), "it stayed at {:?}", new());
  // The page learns where it is now a little after its list is closed.
  assert!(
    within(5000, || eval(&page, "screenX") == 1200),
    "it is at {}",
    eval(&page, "screenX")
  );
  let (_, at) = list();
  assert!(
    (at.left - 1200).abs() <= 12 && (at.top - 530).abs() <= 24,
    "the list is at {at:?}"
  );
  key(&page, "Escape", "Escape", false);
  assert!(within(2000, || new().is_none()));
  list();
  page.dismiss();
  assert!(within(2000, || new().is_none()), "it stayed where the focus left");
}

#[test]
fn text_is_composed_and_the_page_says_where() {
  const FIELDS: &str = "<body style='margin:0'><input id=i style='position:absolute;left:20px;top:40px;width:200px;height:30px;\
                        box-sizing:border-box'><div id=d contenteditable style='position:absolute;left:20px;top:100px;\
                        width:300px;font:20px monospace'>four</div>";
  let (folder, address) = (Folder::new("caret"), site_with(&[("/", FIELDS)]));
  let engine = start(&folder);
  let (page, _events) = open_scaled(&engine, &address, PageOptions::default());
  let caret = || page.caret().wait().unwrap();
  assert_eq!(caret(), None);
  eval(&page, "i.focus()");
  assert_eq!(caret(), Some([30.0, 60.0, 300.0, 45.0]));

  eval(
    &page,
    "d.focus(); getSelection().selectAllChildren(d); getSelection().collapseToEnd()",
  );
  let [x, y, width, height] = caret().unwrap();
  assert!(
    (75.0..135.0).contains(&x) && (145.0..170.0).contains(&y),
    "{:?}",
    (x, y)
  );
  assert!(width == 1.5 && height > 22.0);

  let holds = |text: &str| {
    let same = within(3000, || eval(&page, "d.textContent") == text);
    assert!(same, "{} and not {text}", eval(&page, "d.textContent"));
  };
  page.input(Input::Composition("にほ".into()));
  holds("fourにほ");
  page.input(Input::Composition(String::new()));
  holds("four");
  page.input(Input::Composition("に".into()));
  page.input(Input::Text("日".into()));
  holds("four日");
}

#[test]
fn a_menu_is_the_apps_and_its_commands_are_the_browsers() {
  const PAGE: &str = "<body style='margin:0'><a href='/there' style='display:block;height:50px'>a link</a><input id=i value='some text' \
                      style='display:block;width:300px;height:50px'>";
  let (folder, address) = (Folder::new("menu"), site_with(&[("/", PAGE)]));
  let engine = start(&folder);
  let (asked, heard) = mpsc::channel::<(MenuFor, Vec<MenuItem>)>();
  let shown = Arc::new(Mutex::new(None::<Page>));
  let left = Arc::clone(&shown);
  let options = answering(move |request| match request {
    Request::Menu { of, items, reply } => {
      let page = left.lock().unwrap().clone();
      let all = items.iter().find(|item| item.name == "selectAll").map(|item| item.id);
      let _ = asked.send((of, items));
      std::thread::spawn(move || {
        // As a view does once the app's own menu has the focus.
        page.inspect(Page::dismiss);
        std::thread::sleep(Duration::from_millis(100));
        match all {
          Some(all) => reply.give(all),
          None => reply.refuse(),
        }
      });
    }
    other => other.by_default(),
  });
  let (page, _events) = open_scaled(&engine, &address, options);
  *shown.lock().unwrap() = Some(page.clone());
  let menu = |at: (i32, i32)| {
    let asked = std::iter::repeat_with(|| {
      press_with(&page, at, Button::Right);
      heard.recv_timeout(Duration::from_millis(700)).ok()
    });
    asked.take(10).flatten().next().expect("no menu was asked for")
  };
  let (of, _) = menu((60, 30));
  assert_eq!(
    (of.at, of.link, of.editable),
    ((60, 30), Some(format!("{address}there")), false)
  );
  std::thread::sleep(Duration::from_millis(300));
  let (of, items) = menu((60, 111));
  assert!(of.editable && of.link.is_none(), "{of:?}");
  let paste = items
    .iter()
    .find(|item| item.name == "paste")
    .expect("a field takes a paste");
  assert!(!paste.label.is_empty() && !paste.label.contains('&'), "{paste:?}");
  assert!(items.iter().any(|item| item.name == "inspectElement"));
  assert!(within(3000, || eval(&page, "[i.selectionStart, i.selectionEnd]")
    == json!([0, 9])));
  // Held by its own options, the page would not close.
  *shown.lock().unwrap() = None;
}

#[test]
fn a_page_closes_with_its_menu_open() {
  let engine_last = [true, false];
  for engine_last in engine_last {
    let (folder, address) = (
      Folder::new(&format!("menu-left-{engine_last}")),
      site_with(&[("/", "<body>text")]),
    );
    let engine = start(&folder);
    let (asked, heard) = mpsc::channel();
    let options = answering(move |request| match request {
      Request::Menu { reply, .. } => drop(asked.send(reply)),
      other => other.by_default(),
    });
    let (page, _events) = open_with(&engine, &address, options);
    let menu = std::iter::repeat_with(|| {
      press_with(&page, (20, 10), Button::Right);
      heard.recv_timeout(Duration::from_millis(700)).ok()
    });
    let reply = menu.take(10).flatten().next().expect("no menu was asked for");
    drop(page);
    if engine_last {
      std::thread::sleep(Duration::from_millis(300));
      drop(reply);
      std::thread::sleep(Duration::from_millis(300));
      drop(engine);
    } else {
      drop(engine);
      std::thread::sleep(Duration::from_millis(300));
      drop(reply);
    }
  }
}

fn finger(page: &Page, (x, y): (i32, i32), pen: bool, what: Finger) {
  page.input(Input::Touch {
    x,
    y,
    id: 0,
    pen,
    pressure: Some(0.5),
    what,
  });
  std::thread::sleep(Duration::from_millis(12));
  // The person's own cursor is not the page's to move.
  let mut cursor = POINT::default();
  let _ = unsafe { GetCursorPos(&mut cursor) };
  assert_ne!((cursor.x, cursor.y), (x, y), "the cursor of the system was taken along");
}

#[test]
fn a_finger_scrolls_and_taps_and_a_pen_is_a_pen() {
  const TALL: &str = "<body style='margin:0;height:5000px'><script>said = []; for (const kind of ['touchstart', 'touchend', 'click']) \
                      addEventListener(kind, e => said.push(kind)); addEventListener('pointerdown', e => \
                      said.push(e.pointerType + ' ' + e.pressure.toFixed(1)))</script>";
  let (folder, address) = (Folder::new("touch"), site_with(&[("/", TALL)]));
  let engine = start(&folder);
  let (page, _events) = open_with(&engine, &address, PageOptions::default());
  // The first of a page may be told as clicks alone, while the browser learns that it listens to fingers.
  let tapped = within(6000, || {
    finger(&page, (100, 100), false, Finger::Down);
    finger(&page, (100, 100), false, Finger::Up);
    std::thread::sleep(Duration::from_millis(400));
    eval(&page, "said.includes('touchend') && said.at(-1) == 'click'") == true
  });
  let said = eval(&page, "said.splice(0)");
  assert!(tapped && said.to_string().contains("touch 0.5"), "{said}");
  finger(&page, (100, 400), false, Finger::Down);
  for step in 1..=20 {
    finger(&page, (100, 400 - step * 15), false, Finger::Move);
  }
  finger(&page, (100, 100), false, Finger::Up);
  assert!(
    within(2000, || eval(&page, "scrollY").as_f64().unwrap() > 150.0),
    "{}",
    eval(&page, "[scrollY, said]")
  );
  eval(&page, "said.length = 0");
  finger(&page, (100, 100), true, Finger::Down);
  finger(&page, (100, 100), true, Finger::Up);
  assert!(
    within(2000, || eval(&page, "said.join()")
      .as_str()
      .unwrap()
      .contains("pen 0.5")),
    "{}",
    eval(&page, "said")
  );
}

const TARGET: &str = "<body style='margin:0'><div id=from draggable=true style='width:100px;height:100px;background:red'></div>\
                      <div id=to style='width:300px;height:200px;background:blue'></div><script>said = []; \
                      from.ondragstart = e => e.dataTransfer.setData('text/plain', 'carried'); from.ondragend = () => said.push('end'); \
                      to.ondragenter = to.ondragover = e => e.preventDefault(); to.ondragleave = () => said.push('leave'); \
                      to.ondrop = async e => { e.preventDefault(); const text = e.dataTransfer.getData('text/plain'); \
                      const files = [...e.dataTransfer.files]; said.push('drop ' + text, ...await Promise.all(files.map(file => file.text()))) }</script>";

#[test]
fn files_are_dropped_from_outside_and_an_element_within() {
  let (folder, address) = (Folder::new("drag"), site_with(&[("/", TARGET)]));
  let engine = start(&folder);
  let file = folder.0.join("brought.txt");
  std::fs::create_dir_all(&folder.0).unwrap();
  std::fs::write(&file, "принесено").unwrap();
  let (page, _events) = open_with(&engine, &address, PageOptions::default());
  let drag = |y: i32, what: Dragged| page.input(Input::Drag { x: 50, y, what });
  drag(150, Dragged::Enter(vec![file.clone()]));
  drag(160, Dragged::Over);
  drag(160, Dragged::Leave);
  assert!(within(2000, || eval(&page, "said.splice(0)") == json!(["leave"])));
  drag(150, Dragged::Enter(vec![file]));
  drag(160, Dragged::Over);
  drag(160, Dragged::Drop);
  assert!(
    within(3000, || eval(&page, "said") == json!(["drop ", "принесено"])),
    "{}",
    eval(&page, "said")
  );

  eval(&page, "said.length = 0");
  let carried = std::iter::repeat_with(|| {
    mouse(&page, (50, 50), None, Mouse::Move);
    let down = Mouse::Down {
      button: Button::Left,
      double: false,
    };
    mouse(&page, (50, 50), Some(Button::Left), down);
    for step in 1..=12 {
      mouse(&page, (50, 50 + step * 10), Some(Button::Left), Mouse::Move);
      std::thread::sleep(Duration::from_millis(16));
    }
    mouse(&page, (50, 170), None, Mouse::Up { button: Button::Left });
    within(700, || eval(&page, "said.join()").as_str().unwrap().contains("end"))
  });
  assert!(carried.take(8).any(|carried| carried), "{}", eval(&page, "said"));
  assert_eq!(eval(&page, "said.join()"), "drop carried,end");
}

#[test]
fn copying_and_pasting_are_the_pages() {
  // The page takes both for itself, so that the clipboard of whoever runs this is left alone.
  const PAGE: &str = "<input id=i value=text><script>said = []; for (const kind of ['copy', 'cut', 'paste']) \
                      document.addEventListener(kind, e => { e.preventDefault(); said.push(kind) })</script>";
  let (folder, address) = (Folder::new("copy"), site_with(&[("/", PAGE)]));
  let engine = start(&folder);
  let (page, _events) = open_with(&engine, &address, PageOptions::default());
  eval(&page, "i.focus(); i.select()");
  key(&page, "c", "KeyC", true);
  key(&page, "ч", "KeyX", true);
  key(&page, "v", "KeyV", true);
  assert!(
    within(2000, || eval(&page, "said.join()") == "copy,cut,paste"),
    "{}",
    eval(&page, "said")
  );
}
