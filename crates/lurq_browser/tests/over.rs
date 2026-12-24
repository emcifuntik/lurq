//! What a page opens, drawn by lurq over a real page. Needs the machine's WebView2; its window is past every monitor.
#![cfg(windows)]

#[path = "../../lurq_browser_engine/tests/common/mod.rs"]
mod common;
mod stage;

use std::{
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use common::{Folder, drawn_by_the_system, site_with};
use lurq::{
  app::{
    App, Tree,
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
    events::{ImeEvent, MouseButton},
  },
  components::{Column, Row},
  core::{Locale, Signal},
  node::Element,
};
use lurq_browser::{Browser, EngineOptions, Life, Opens, PageOptions, Revive, Right, Rules, WebPage, WebView};
use serde_json::{Value, json};
use stage::Stage;

#[derive(Clone)]
struct Shown(WebPage, Signal<bool>);

impl PartialEq for Shown {
  fn eq(&self, other: &Self) -> bool {
    self.0 == other.0
  }
}

impl DevtoolsInspectable for Shown {}

/// The page is 40 pixels below the window's top.
struct Root;

impl Component for Root {
  type Props = Shown;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let Shown(page, is_there) = ctx.props::<Shown>().clone();
    let view = is_there.get().then(|| WebView::new(&page));
    Column::new()
      .child(Row::new().size(1280.0, 40.0))
      .child(Row::new().size(1280.0, 720.0).with_children(view))
  }
}

const PAGE: &str = "<!doctype html><body style='margin:0'><style>input,select{position:absolute;left:20px;width:200px;height:30px;\
  box-sizing:border-box}</style><select id=s style='top:20px'><option value=1>one<option value=2 disabled>two\
  <optgroup label=More><option value=3 selected>three<option value=4>four</optgroup></select>\
  <input id=day type=date value=2026-12-24 style='top:60px'><input id=week type=week value=2026-W52 style='top:100px'>\
  <input id=at type=time value=13:30 style='top:140px'><input id=color type=color value='#336699' style='top:180px'>\
  <input id=month type=month value=2026-12 style='top:220px'><input id=both type=datetime-local style='top:260px' \
  value=2026-12-24T13:30><script>said = []; moves = 0; addEventListener('mousemove', () => moves++); \
  addEventListener('change', e => said.push(e.target.id + '=' + e.target.value))</script>";

/// Its fields are let go of in this order: the folder once the browser no longer holds it.
struct Fixture {
  stage: Stage,
  page: WebPage,
  is_there: Signal<bool>,
  site: String,
  _folder: Folder,
}

fn open(name: &str, locale: &str, options: PageOptions) -> Fixture {
  static PAGES: [(&str, &str); 1] = [("/", PAGE)];
  let folder = Folder::new(name);
  let browser = Browser::start(EngineOptions {
    folder: folder.0.clone(),
    ..Default::default()
  })
  .unwrap();
  let site = site_with(&PAGES);
  let page = browser.open(&site, options);
  let (mut app, mut tree) = (App::new(), Tree::new());
  app.set_locale(Locale::for_tag(locale));
  let is_there = Signal::new(true);
  tree.mount_root::<Root>(&mut app, Shown(page.clone(), is_there.clone()));
  let mut f = Fixture {
    stage: Stage::new(app, tree),
    page,
    is_there,
    site,
    _folder: folder,
  };
  // A page just begun takes a moment to be led the pointer.
  f.until("the page hears the pointer", |f| {
    f.stage.tree.mouse_move(600.0, 700.0);
    f.stage.tree.mouse_move(601.0, 700.0);
    f.page.eval("window.moves > 0").wait() == Ok(json!(true))
  });
  f
}

impl Fixture {
  fn eval(&self, script: &str) -> Value {
    self.page.eval(script).wait().unwrap()
  }

  fn until(&mut self, what: &str, is: impl Fn(&mut Self) -> bool) {
    let from = Instant::now();
    loop {
      self.stage.pass();
      if is(self) {
        return;
      }
      if from.elapsed() > Duration::from_secs(10) {
        let got = self
          .page
          .eval("[String(window.got), at.value]")
          .wait_for(Duration::from_millis(300));
        panic!("not so in time: {what}; shown: {:?}; got {got:?}", self.stage.texts());
      }
      std::thread::sleep(Duration::from_millis(20));
    }
  }

  /// While a dialog is open the page says nothing.
  fn is(&self, script: &str, value: impl Into<Value>) -> bool {
    self.page.eval(script).wait_for(Duration::from_millis(300)) == Ok(value.into())
  }

  /// At a point of the page.
  fn press(&mut self, x: f32, y: f32) {
    self.stage.press(x, y + 40.0, MouseButton::Left);
  }

  fn shows(&mut self, text: &str) {
    self.until(text, |f| f.stage.says(text).is_some());
  }

  fn is_gone(&mut self, text: &str) {
    self.until(&format!("{text} is gone"), |f| f.stage.says(text).is_none());
  }

  fn writes(&mut self, text: &str) {
    self.stage.tree.ime(ImeEvent::Commit(text.into()));
  }
}

#[test]
fn a_list_is_lurqs() {
  let mut f = open("over-list", "en", PageOptions::default());
  f.press(60.0, 35.0);
  f.shows("four");
  f.shows("More");
  let (_, y) = f.stage.says("one").unwrap();
  assert!(y > 40.0 + 50.0, "the list is over its field: {y}");
  f.stage.press_what_says("four");
  f.until("four is chosen", |f| f.is("said.join()", "s=4"));
  f.is_gone("four");
  assert_eq!(drawn_by_the_system(), []);

  // By the keys, which go to the page again once it is closed.
  f.stage.key(" ");
  f.shows("one");
  f.until("the list has the keys", |f| {
    f.stage.key("Home");
    f.stage.key("Enter");
    f.eval("said.at(-1)") == "s=1"
  });
  f.is_gone("four");
  f.stage.key("F4");
  f.shows("four");
  f.stage.key("Escape");
  f.is_gone("four");
  f.press(60.0, 35.0);
  f.stage.press_what_says("one");
  f.is_gone("four");
  assert_eq!(
    f.eval("[said.length, s.value, document.activeElement.id]"),
    json!([2, "1", "s"])
  );
}

#[test]
fn suggestions_are_lurqs_and_the_field_is_typed_in() {
  let mut f = open("over-suggestions", "en", PageOptions::default());
  f.eval(
    "document.body.insertAdjacentHTML('beforeend', '<input id=city list=cities style=top:300px><datalist id=cities>\
     <option>Kyiv<option value=Lviv label=West>L<option>Kharkiv</datalist>'); city.oninput = e => said.push(e.inputType); 0",
  );
  f.press(60.0, 315.0);
  f.shows("Kharkiv");
  f.shows("West");
  f.stage.key("k");
  f.until("only what fits is offered", |f| {
    f.is("city.value", "k") && f.stage.says("Lviv").is_none()
  });
  f.shows("Kyiv");
  f.stage.key("ArrowDown");
  f.stage.key("ArrowDown");
  f.stage.key("Enter");
  f.until("the second is taken", |f| f.is("city.value", "Kharkiv"));
  f.is_gone("Kharkiv");
  f.eval("said.length = 0; city.value = ''");
  f.press(60.0, 315.0);
  f.stage.press_what_says("Lviv");
  f.until("it is taken by a press", |f| {
    f.is("said.join()", "insertReplacementText,city=Lviv")
  });
  f.is_gone("Lviv");
  // The page has its field as it was once it is left.
  assert_eq!(f.eval("[document.activeElement.id, city.list]"), json!(["city", null]));
  assert_eq!(f.eval("city.blur(); city.getAttribute('list')"), "cities");
  assert_eq!(drawn_by_the_system(), []);
}

#[test]
fn a_date_a_time_and_a_color_are_lurqs() {
  let mut f = open("over-pickers", "en", PageOptions::default());
  f.press(205.0, 75.0);
  f.shows("December 2026");
  f.stage.press_what_says("17");
  f.until("a day is chosen", |f| f.is("day.value", "2026-12-17"));
  f.is_gone("December 2026");
  f.press(205.0, 75.0);
  f.stage.press_what_says("Clear");
  f.until("it is empty", |f| f.is("day.value", ""));

  f.press(205.0, 115.0);
  f.stage.press_what_says("9");
  f.until("a week is chosen", |f| f.is("week.value", "2026-W50"));
  f.press(205.0, 235.0);
  f.stage.press_what_says("Mar");
  f.until("a month is chosen", |f| f.is("month.value", "2026-03"));

  f.press(205.0, 155.0);
  f.stage.press_what_says("14");
  f.stage.press_what_says("Done");
  f.until("an hour is chosen", |f| f.is("at.value", "14:30"));
  f.press(205.0, 275.0);
  f.stage.press_what_says("31");
  f.stage.press_what_says("Done");
  f.until("a day and an hour are chosen", |f| {
    f.is("both.value", "2026-12-31T13:30")
  });

  f.press(100.0, 195.0);
  f.shows("#336699");
  f.stage.key("Escape");
  f.is_gone("#336699");
  assert_eq!(f.eval("color.value"), "#336699");
  assert_eq!(drawn_by_the_system(), []);
}

/// As the browser's own do.
#[test]
fn a_press_on_its_field_closes_what_is_open() {
  let mut f = open("over-again", "en", PageOptions::default());
  // The arrow of the select; the little calendar, and what is written beside it; the color.
  for (at, shown) in [
    ((60.0, 35.0), "four"),
    ((205.0, 75.0), "December 2026"),
    ((205.0, 155.0), "Done"),
    ((100.0, 195.0), "#336699"),
  ] {
    for again in [at, (40.0, at.1)] {
      f.press(at.0, at.1);
      f.shows(shown);
      f.press(again.0, again.1);
      f.is_gone(shown);
      // Not opened again by the same press.
      for _ in 0..15 {
        f.stage.pass();
        std::thread::sleep(Duration::from_millis(20));
        assert!(f.stage.says(shown).is_none(), "{shown} is open again");
      }
    }
  }
  assert_eq!(f.eval("said.length"), 0);
  // The keys are the page's again.
  f.press(205.0, 75.0);
  f.shows("December 2026");
  f.press(205.0, 75.0);
  f.is_gone("December 2026");
  f.stage.key("F4");
  f.shows("December 2026");
}

#[test]
fn a_dialog_is_lurqs_and_in_the_apps_language() {
  let mut f = open("over-dialogs", "uk", PageOptions::default());
  let ask = |f: &Fixture, script: &str| {
    f.eval(&format!(
      "window.got = 'nothing'; setTimeout(() => {{ got = {script} }}, 0)"
    ));
  };
  ask(&f, "confirm('Точно?')");
  f.shows("127.0.0.1 каже");
  f.shows("Точно?");
  assert!(f.stage.says("Більше не показувати діалоги цієї сторінки").is_none());
  f.stage.press_what_says("Гаразд");
  f.until("it is agreed to", |f| f.is("got", true));
  ask(&f, "confirm('Точно?')");
  f.stage.press_what_says("Скасувати");
  f.until("it is refused", |f| f.is("got", false));

  ask(&f, "prompt('Як вас звати?', 'Іван')");
  f.shows("Як вас звати?");
  f.until("the field has the focus", |f| f.stage.tree.ime_allowed());
  f.stage.tree.key_down("a".into(), "KeyA".into(), false, true, false);
  f.writes("Марія");
  f.stage.key("Enter");
  f.until("it is answered", |f| f.is("got", "Марія"));

  // One dialog after another may be ended at once.
  ask(&f, "alert('раз')");
  f.stage.press_what_says("Більше не показувати діалоги цієї сторінки");
  f.stage.press_what_says("Гаразд");
  f.until("it is read", |f| f.is("got", Value::Null));
  ask(&f, "[alert('два'), confirm('три')]");
  f.until("no more are shown", |f| f.is("got", json!([null, false])));
}

#[test]
fn a_page_that_waits_can_be_left() {
  let mut f = open("over-leaves", "en", PageOptions::default());
  f.eval("setTimeout(() => alert('stay here'), 0)");
  f.shows("stay here");
  let elsewhere = format!("{}elsewhere", f.site);
  f.page.go(&elsewhere);
  f.until("it is elsewhere", |f| {
    f.page.eval("location.pathname").wait() == Ok(json!("/elsewhere"))
  });
  f.is_gone("stay here");

  // Where nobody sees the page, nobody is waited for.
  f.eval("setTimeout(() => alert('anyone?'), 0)");
  f.shows("anyone?");
  f.is_there.set(false);
  f.until("it is passed over", |f| {
    f.page.eval("1").wait_for(Duration::from_millis(300)) == Ok(json!(1))
  });
  assert_eq!(f.eval("alert('anyone?'); 2"), 2);
}

#[test]
fn a_site_signs_a_person_in() {
  let mut f = open("over-sign-in", "en", PageOptions::default());
  let secret = format!("{}secret", f.site);
  f.page.go(&secret);
  f.shows("Sign in to 127.0.0.1");
  f.until("the field has the focus", |f| f.stage.tree.ime_allowed());
  f.writes("person");
  f.stage.key("Tab");
  f.writes("word");
  f.stage.key("Enter");
  f.until("the page is there", |f| {
    f.page.eval("document.body.innerText").wait() == Ok(json!("ok"))
  });
  f.is_gone("Sign in to 127.0.0.1");
}

#[test]
fn a_right_is_asked_for_and_remembered() {
  let rules = Rules::default();
  let kept = Arc::new(Mutex::new(String::new()));
  let into = Arc::clone(&kept);
  rules.on_change(move |rules| *into.lock().unwrap() = rules.to_json());
  let options = PageOptions {
    on_request: rules.requests(|_| Opens::Here),
    ..Default::default()
  };
  let mut f = open("over-rights", "en", options);
  let ask = |f: &Fixture| {
    f.eval("window.got = 'nothing'; Notification.requestPermission().then(said => got = said); 0");
  };
  ask(&f);
  f.shows("127.0.0.1 asks for permission");
  f.shows("Show notifications");
  f.stage.press_what_says("Remember my answer");
  f.stage.press_what_says("Block");
  f.until("it is refused", |f| f.is("got", "denied"));
  assert!(
    kept.lock().unwrap().contains("notifications"),
    "{}",
    kept.lock().unwrap()
  );
  ask(&f);
  f.until("it is not asked again", |f| f.is("got", "denied"));
  assert!(f.stage.says("Block").is_none());

  if let Some(question) = rules.settle(
    &f.site,
    Right::Agent("click".into()),
    lurq_browser::Reply::new(|_: Option<()>| {}),
  ) {
    f.page.ask(question);
  }
  f.stage.press_what_says("Allow");
  f.is_gone("Allow");
}

#[test]
fn a_page_that_crashed_says_so_and_is_loaded_again() {
  let options = PageOptions {
    revive: Revive::NEVER,
    ..Default::default()
  };
  let mut f = open("over-crashed", "en", options);
  f.press(60.0, 35.0);
  f.shows("four");
  let _ = f.page.cdp("Page.crash", json!({})).wait();
  f.shows("This page crashed");
  assert!(f.stage.says("four").is_none(), "its list is still open");
  assert!(matches!(f.page.life().get_untracked(), Life::Crashed(_)));
  f.stage.press_what_says("Load again");
  f.is_gone("This page crashed");
  f.until("it is loaded anew", |f| {
    f.page.eval("said.length").wait() == Ok(json!(0))
  });
}
