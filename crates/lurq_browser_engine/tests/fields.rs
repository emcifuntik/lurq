//! Lists and pickers, given to the app. Needs the machine's WebView2; a test fails where the browser opens a window.
#![cfg(windows)]

mod common;

use std::{
  sync::{Mutex, mpsc},
  time::Duration,
};

use common::{
  Folder, answering, drawn_by_the_system, eval, key, open_scaled, open_with, press_with, site_with, start, within,
};
use lurq_browser_engine::{Button, Engine, ListItem, Page, PageOptions, PickerFor, PickerKind, Reply, Request};
use serde_json::json;

enum Asked {
  List([f64; 4], Vec<ListItem>, Option<usize>, Reply<usize>),
  Picker(PickerFor, Reply<String>),
}

type Heard = mpsc::Receiver<Asked>;

fn hearing() -> (PageOptions, Heard) {
  let (told, heard) = mpsc::channel();
  let told = Mutex::new(told);
  let options = answering(move |request| {
    let asked = match request {
      Request::List {
        at,
        items,
        chosen,
        reply,
      } => Asked::List(at, items, chosen, reply),
      Request::Picker { of, reply } => Asked::Picker(of, reply),
      other => return other.by_default(),
    };
    drop(told.lock().unwrap().send(asked));
  });
  (options, heard)
}

/// What a page says it heard, once it hears the pointer at all.
const HEARS: &str = "<script>said = []; for (const kind of ['input', 'change']) addEventListener(kind, e => \
                     said.push(e.type + ' ' + e.target.id + '=' + e.target.value)); moves = 0; \
                     addEventListener('mousemove', () => moves++)</script>";

fn ready(page: &Page) {
  let hears = |x| {
    common::mouse(page, (x, 3), None, lurq_browser_engine::Mouse::Move);
    eval(page, "moves > 0") == true
  };
  assert!(within(6000, || hears(3) || hears(4)));
}

const SOON: Duration = Duration::from_secs(5);
/// Long enough for a request to come, and for the browser to open a window.
const NONE: Duration = Duration::from_millis(500);

fn list(heard: &Heard) -> ([f64; 4], Vec<ListItem>, Option<usize>, Reply<usize>) {
  match heard.recv_timeout(SOON).expect("no list is asked for") {
    Asked::List(at, items, chosen, reply) => (at, items, chosen, reply),
    Asked::Picker(of, _) => panic!("{of:?}"),
  }
}

fn picker(heard: &Heard) -> (PickerFor, Reply<String>) {
  match heard.recv_timeout(SOON).expect("no picker is asked for") {
    Asked::Picker(of, reply) => (of, reply),
    Asked::List(..) => panic!("a list"),
  }
}

fn nothing(heard: &Heard, what: &str) {
  assert!(heard.recv_timeout(NONE).is_err(), "{what}");
  assert_eq!(drawn_by_the_system().len(), 0, "{what}: a window of the browser's");
}

const LIST: &str = "<!doctype html><body style='margin:0'><select id=s style='position:absolute;left:20px;top:30px;width:200px;height:30px'>\
  <option value=1>one<optgroup label=more><option value=2 disabled>two<option value=3 selected>three</optgroup><hr>\
  <option hidden>ghost<option value=5>five</select>\
  <select id=own style='position:absolute;left:20px;top:80px;width:200px;height:30px'><option>a<option>b</select>\
  <select id=stops style='position:absolute;left:20px;top:130px;width:200px;height:30px'><option>a<option>b</select>\
  <select id=off disabled style='position:absolute;left:20px;top:180px;width:200px;height:30px'><option>a<option>b</select>\
  <select id=many multiple size=2 style='position:absolute;left:20px;top:230px;width:200px;height:60px'><option>a<option>b</select>\
  <button id=shows style='position:absolute;left:300px;top:30px;width:90px;height:30px' onclick='s.showPicker()'>show</button>\
  <script>own.onmousedown = e => e.preventDefault(); stops.onmousedown = e => e.stopPropagation()</script>";

fn listed(name: &str) -> (Folder, Engine, Page, Heard) {
  static PAGES: [(&str, &str); 1] = [("/", LIST)];
  let folder = Folder::new(name);
  let engine = start(&folder);
  let (options, heard) = hearing();
  let (page, _events) = open_scaled(&engine, &site_with(&PAGES), options);
  eval(&page, &HEARS.replace("<script>", "").replace("</script>", ""));
  ready(&page);
  (folder, engine, page, heard)
}

fn press(page: &Page, (x, y): (i32, i32)) {
  press_with(page, (x * 3 / 2, y * 3 / 2), Button::Left);
}

#[test]
fn a_list_is_the_apps_to_draw() {
  let (_folder, _engine, page, heard) = listed("app-list");
  press(&page, (60, 45));
  let (at, items, chosen, reply) = list(&heard);
  assert_eq!(at, [30.0, 45.0, 300.0, 45.0]);
  let item = |number, label: &str, group: Option<&str>, enabled, parted| ListItem {
    number,
    label: label.into(),
    group: group.map(str::to_owned),
    enabled,
    parted,
  };
  assert_eq!(
    items,
    [
      item(0, "one", None, true, false),
      item(1, "two", Some("more"), false, false),
      item(2, "three", Some("more"), true, false),
      item(4, "five", None, true, false),
    ]
  );
  assert_eq!(chosen, Some(2));
  reply.give(4);
  assert!(within(3000, || eval(&page, "said.join()") == "input s=5,change s=5"));
  assert_eq!(eval(&page, "document.activeElement.id"), "s");
  nothing(&heard, "a list was drawn by the browser too");

  // Closed with nothing chosen, and with what was chosen before.
  eval(&page, "said.length = 0");
  press(&page, (60, 45));
  list(&heard).3.refuse();
  press(&page, (60, 45));
  list(&heard).3.give(4);
  nothing(&heard, "it is asked for once");
  assert_eq!(eval(&page, "said.length + s.value"), "05");
}

#[test]
fn a_list_is_opened_as_the_browser_opens_it() {
  let (_folder, _engine, page, heard) = listed("list-ways");
  eval(&page, "s.focus()");
  let alt = |name: &str| {
    for down in [true, false] {
      page.input(lurq_browser_engine::Input::Key(lurq_browser_engine::Key {
        key: name.into(),
        code: name.into(),
        down,
        modifiers: lurq_browser_engine::Modifiers {
          alt: true,
          ..Default::default()
        },
      }));
    }
  };
  key(&page, " ", "Space", false);
  list(&heard);
  key(&page, "F4", "F4", false);
  list(&heard);
  alt("ArrowDown");
  list(&heard);
  press(&page, (340, 45));
  assert_eq!(list(&heard).0[0], 30.0);
  // The page has hold of the event, but does not keep the list from opening.
  press(&page, (60, 145));
  assert_eq!(list(&heard).1.len(), 2);

  press(&page, (60, 95));
  nothing(&heard, "the page has a list of its own there");
  press(&page, (60, 195));
  nothing(&heard, "it is disabled");
  press(&page, (60, 245));
  nothing(&heard, "it is a list already");
  assert_eq!(eval(&page, "many.value"), "a");
  eval(&page, "s.focus(); s.value = 1");
  key(&page, "ArrowDown", "ArrowDown", false);
  nothing(&heard, "an arrow changes it in its place");
  assert_eq!(eval(&page, "s.value"), "3");
  key(&page, "Enter", "Enter", false);
  nothing(&heard, "Enter opens none");
}

const PICKERS: &str = "<!doctype html><body style='margin:0'><style>input,label,button{position:absolute;left:20px;width:200px;height:30px;\
  box-sizing:border-box}</style>\
  <input id=date type=date style='top:10px' value=2026-12-24 min=2026-01-01 max=2026-12-31 step=7 required>\
  <input id=month type=month style='top:50px'><input id=week type=week style='top:90px' value=2026-W52>\
  <input id=time type=time style='top:130px' value=13:30 step=900><input id=both type=datetime-local style='top:170px'>\
  <input id=color type=color style='top:210px' value=#ff8800 list=l><datalist id=l><option>#ff0000<option>#00ff00</datalist>\
  <input id=unseen type=color style='display:none'><button style='top:250px' onclick='unseen.click()'>color</button>\
  <label style='top:290px' for=color>color</label><input id=fixed type=date style='top:330px' readonly value=2026-12-24>";

#[test]
fn a_picker_is_the_apps_to_draw() {
  static PAGES: [(&str, &str); 1] = [("/", PICKERS)];
  let folder = Folder::new("pickers");
  let engine = start(&folder);
  let (options, heard) = hearing();
  let (page, _events) = open_with(&engine, &site_with(&PAGES), options);
  eval(&page, &HEARS.replace("<script>", "").replace("</script>", ""));
  ready(&page);
  let press = |x, y| press_with(&page, (x, y), Button::Left);

  press(205, 25);
  let (of, reply) = picker(&heard);
  let date = PickerFor {
    at: [20.0, 10.0, 200.0, 30.0],
    kind: PickerKind::Date,
    value: "2026-12-24".into(),
    min: Some("2026-01-01".into()),
    max: Some("2026-12-31".into()),
    step: Some(7.0),
    suggested: Vec::new(),
    required: true,
  };
  assert_eq!(of, date);
  reply.give("2026-12-17".into());
  assert!(within(3000, || eval(&page, "said.join()")
    == "input date=2026-12-17,change date=2026-12-17"));
  press(40, 25);
  nothing(&heard, "a press on the date's own text is to write there");
  assert_eq!(eval(&page, "document.activeElement.id"), "date");
  key(&page, "F4", "F4", false);
  assert_eq!(picker(&heard).0.value, "2026-12-17");

  for (top, kind, value) in [
    (50, PickerKind::Month, ""),
    (90, PickerKind::Week, "2026-W52"),
    (130, PickerKind::Time, "13:30"),
    (170, PickerKind::DateTime, ""),
  ] {
    press(205, top + 15);
    let (of, _reply) = picker(&heard);
    assert_eq!((of.kind, of.value.as_str(), of.at[1]), (kind, value, f64::from(top)));
  }

  eval(&page, "said.length = 0");
  press(100, 225);
  let (of, reply) = picker(&heard);
  assert_eq!((of.kind, of.value.as_str()), (PickerKind::Color, "#ff8800"));
  assert_eq!(of.suggested, ["#ff0000", "#00ff00"]);
  reply.give("#336699".into());
  assert!(within(3000, || eval(&page, "said.join()")
    == "input color=#336699,change color=#336699"));
  press(100, 305);
  assert_eq!(picker(&heard).0.value, "#336699");
  press(205, 345);
  nothing(&heard, "it may not be changed");
}

#[test]
fn a_color_is_asked_for_by_a_button_too() {
  static PAGES: [(&str, &str); 1] = [("/", PICKERS)];
  let folder = Folder::new("color-button");
  let engine = start(&folder);
  let (options, heard) = hearing();
  let (page, _events) = open_with(&engine, &site_with(&PAGES), options);
  eval(&page, &HEARS.replace("<script>", "").replace("</script>", ""));
  ready(&page);
  press_with(&page, (100, 265), Button::Left);
  let (of, reply) = picker(&heard);
  assert_eq!((of.kind, of.at), (PickerKind::Color, [20.0, 250.0, 200.0, 30.0]));
  reply.give("#112233".into());
  assert!(within(3000, || eval(&page, "unseen.value") == "#112233"));
  nothing(&heard, "once");
}

#[test]
fn a_field_in_a_frame_is_where_it_is_in_the_page() {
  const FIELD: &str = "<!doctype html><body style='margin:0'><select style='position:absolute;left:10px;top:5px;width:100px;height:30px'>\
     <option>a<option>b</select><script>onchange = e => top.postMessage(e.target.value, '*')</script>";
  const WITHIN: &str = "<!doctype html><body style='margin:0'><iframe src=/field style='position:absolute;left:40px;top:20px;width:300px;\
     height:200px;border:3px solid'></iframe>";
  static PAGES: [(&str, &str); 3] = [("/field", FIELD), ("/within", WITHIN), ("/", "<!doctype html><body>")];
  let folder = Folder::new("frames");
  let engine = start(&folder);
  let (options, heard) = hearing();
  let site = site_with(&PAGES);
  let (page, _events) = open_scaled(&engine, &site, options);
  // The one is of this site, and in its process; the other is of another, with a frame of this site in it.
  let other = site.replace("127.0.0.1", "localhost");
  eval(
    &page,
    &format!(
      "{}; for (const [left, src] of [[100, '{site}field'], [500, '{other}within']]) {{ const f = document.createElement('iframe'); \
       f.src = src; f.style.cssText = `position:absolute;top:50px;left:${{left}}px;width:350px;height:300px;border:2px solid`; \
       document.body.append(f) }} heard = []; onmessage = e => heard.push(e.data)",
      HEARS.replace("<script>", "").replace("</script>", "")
    ),
  );
  ready(&page);
  let asked = |at: (i32, i32)| {
    // A frame of another process is led the pointer a while after it is there.
    let asked = std::iter::repeat_with(|| {
      press(&page, at);
      heard.recv_timeout(NONE).ok()
    });
    let mut asked = asked.take(20).flatten().next().expect("no list is asked for");
    // Of the presses it took, the last is answered.
    while let Ok(newer) = heard.recv_timeout(NONE) {
      asked = newer;
    }
    match asked {
      // A border of 3 pixels is drawn 4 wide at 150%.
      Asked::List(at, .., reply) => (at.map(|side| (side / 1.5).round()), reply),
      Asked::Picker(..) => panic!("a picker"),
    }
  };
  let (at, reply) = asked((150, 70));
  assert_eq!(at, [112.0, 57.0, 100.0, 30.0]);
  reply.give(1);
  assert!(within(3000, || eval(&page, "heard.join()") == "b"));
  let (at, reply) = asked((590, 95));
  assert_eq!(at, [555.0, 80.0, 100.0, 30.0]);
  reply.give(1);
  assert!(within(3000, || eval(&page, "heard.join()") == "b,b"));
}

#[test]
fn a_page_does_not_see_who_takes_its_lists() {
  let (_folder, _engine, page, heard) = listed("unseen-script");
  assert_eq!(
    eval(
      &page,
      "[typeof lurqAsk, typeof lurqPlace, typeof lurqGive, HTMLSelectElement.prototype.showPicker.name]"
    ),
    json!(["undefined", "undefined", "undefined", "showPicker"])
  );
  // Nor may its scripts have a list opened with no press of a person.
  eval(
    &page,
    "s.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0 }))",
  );
  nothing(&heard, "a script pressed");
  let by_itself = |script: &str| {
    let said = page
      .cdp("Runtime.evaluate", json!({ "expression": script }))
      .wait()
      .unwrap();
    said["result"]["value"].clone()
  };
  // What the test asked before counted as a press, for some seconds.
  assert!(within(10_000, || by_itself("navigator.userActivation.isActive") == false));
  assert_eq!(
    by_itself("try { s.showPicker(); 'shown' } catch (error) { error.name }"),
    "NotAllowedError"
  );
  nothing(&heard, "a script showed it");
}
