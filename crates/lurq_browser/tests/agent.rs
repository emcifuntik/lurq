//! An agent at its desk. Needs the machine's WebView2. A window, where there is one, is past every monitor.
#![cfg(windows)]

#[path = "../../lurq_browser_engine/tests/common/mod.rs"]
mod common;
mod stage;

use std::{
  pin::pin,
  sync::{Arc, mpsc},
  task::{Context, Poll, Wake, Waker},
  thread::Thread,
  time::{Duration, Instant},
};

use common::{Folder, site_with, within};
use lurq::{
  app::{
    App, Tree,
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
    events::MouseButton,
  },
  core::Signal,
  node::Element,
};
use lurq_browser::{
  AtWork, Browser, EngineOptions, JournalOptions, Lasts, Opens, PageOptions, Request, Rules, WebPage, WebView,
  agent::{AgentOptions, Answer, Desk, Tool},
};
use serde_json::{Value, json};
use stage::Stage;

static PAGES: [(&str, &str); 5] = [
  (
    "/",
    "<!doctype html><title>Shop</title><style>body{margin:0}</style>
    <button onclick=\"fetch('/after-500').then(() => said.textContent = 'bought')\">Buy</button>
    <button onclick=\"said.textContent = confirm('Sure?') ? 'yes' : 'no'\">Remove</button>
    <button onclick=\"for (;;) {}\">Hang</button><button onclick=\"for (;;) alert('again')\">Nag</button>
    <form action=/found><input name=q aria-label=Search value=old></form>
    <input type=date aria-label=Day onchange=\"said.textContent = this.value\">
    <select aria-label=Size onchange=\"said.textContent = this.value\"><option value=s>Small<option value=l>Large</select>
    <a href=/other target=_blank>Elsewhere</a>
    <iframe srcdoc='<button onclick=\"parent.said.textContent = 1 + 1\">Within</button>'></iframe>
    <p id=said>nothing</p><div style=height:4000px></div><button onclick=\"said.textContent = 'far'\">Far</button>
    <input aria-label=Keys onkeydown=\"said.textContent = [event.ctrlKey, event.key, event.code]\">",
  ),
  (
    "/field",
    "<style>body{margin:0}</style><form onsubmit=\"console.log('written ' + field.value); return false\">
    <input id=field style=width:200px;height:40px></form>",
  ),
  ("/found", "<title>Found</title><p>found"),
  ("/other", "<title>Other</title><p>elsewhere"),
  ("/long", "<script>for (let n = 0; n < 900; n++) document.write(`<p>line ${n}`)</script>"),
];

struct Unparks(Thread);

impl Wake for Unparks {
  fn wake(self: Arc<Self>) {
    self.0.unpark();
  }
}

fn now<T>(work: impl Future<Output = T>) -> T {
  let waker = Waker::from(Arc::new(Unparks(std::thread::current())));
  let mut work = pin!(work);
  loop {
    match work.as_mut().poll(&mut Context::from_waker(&waker)) {
      Poll::Ready(done) => return done,
      Poll::Pending => std::thread::park(),
    }
  }
}

fn browser(name: &str) -> (Folder, Browser) {
  let folder = Folder::new(name);
  let browser = Browser::start(EngineOptions {
    folder: folder.0.clone(),
    ..Default::default()
  });
  (folder, browser.unwrap())
}

fn options() -> AgentOptions {
  AgentOptions {
    tools: Tool::ALL.to_vec(),
    ..Default::default()
  }
}

fn call(desk: &Desk, tool: &str, args: Value) -> Result<Value, String> {
  match now(desk.call(&format!("page_{tool}"), args))? {
    Answer::Json(said) => Ok(said),
    picture => panic!("{picture:?}"),
  }
}

/// The number the agent is given for what is so called.
fn node(desk: &Desk, page: u64, name: &str) -> Value {
  let said = call(desk, "read", json!({ "page": page })).unwrap();
  let text = said["text"].as_str().unwrap();
  let line = text
    .lines()
    .find(|line| line.contains(&format!("\"{name}\"")))
    .unwrap_or_else(|| panic!("{name}: {text}"));
  let number = line.split_once('[').unwrap().1.split_once(']').unwrap().0;
  json!(number.parse::<u64>().unwrap())
}

fn said(page: &WebPage) -> String {
  page
    .eval("said.textContent")
    .wait()
    .unwrap()
    .as_str()
    .unwrap()
    .to_owned()
}

fn at_desk(browser: &Browser, address: &str, options: AgentOptions) -> (Desk, WebPage) {
  let desk = Desk::new(options);
  let page = browser.open(
    address,
    PageOptions {
      journal: JournalOptions::all(),
      ..Default::default()
    },
  );
  desk.put(&page);
  assert_eq!(call(&desk, "wait", json!({})).unwrap()["settled"], true);
  (desk, page)
}

#[test]
fn an_act_is_answered_once_what_it_began_is_over() {
  let (_folder, browser) = browser("agent-acts");
  let (desk, page) = at_desk(&browser, &site_with(&PAGES), options());
  let act = |tool: &str, name: &str, with: Value| {
    let mut args = with;
    args["node"] = node(&desk, 1, name);
    call(&desk, tool, args)
  };
  let answer = act("click", "Buy", json!({})).unwrap();
  assert_eq!((said(&page).as_str(), &answer["title"]), ("bought", &json!("Shop")));
  let log = call(&desk, "log", json!({ "since": answer["log_since"] })).unwrap();
  assert!(log["log"].as_str().unwrap().contains("/after-500 → 200"), "{log}");

  act("click", "Far", json!({})).unwrap();
  assert_eq!(said(&page), "far");
  act("click", "Within", json!({})).unwrap();
  assert_eq!(said(&page), "2", "a frame's button");
  act("choose", "Size", json!({ "option": "Large" })).unwrap();
  assert_eq!(said(&page), "l");
  let none = act("choose", "Size", json!({ "option": "Huge" })).unwrap_err();
  assert!(none.contains("Small") && none.contains("Large"), "{none}");
  act("type", "Day", json!({ "text": "2026-12-24" })).unwrap();
  assert_eq!(said(&page), "2026-12-24");
  assert!(
    act("type", "Day", json!({ "text": "tomorrow" }))
      .unwrap_err()
      .contains("date")
  );
  act("click", "Keys", json!({})).unwrap();
  call(&desk, "key", json!({ "key": "ctrl+k" })).unwrap();
  assert_eq!(said(&page), "true,k,KeyK");

  let top = || page.eval("scrollY").wait().unwrap().as_f64().unwrap();
  act("scroll", "Buy", json!({})).unwrap();
  assert_eq!(top(), 0.0);
  call(&desk, "scroll", json!({ "down": 700 })).unwrap();
  assert!(within(2000, || top() == 700.0), "{}", top());

  let value = call(
    &desk,
    "eval",
    json!({ "script": "fetch('/after-300').then(() => 40 + 2)" }),
  )
  .unwrap();
  assert_eq!(value["value"], 42);
  let found = act("type", "Search", json!({ "text": "hat", "enter": true })).unwrap();
  assert_eq!(found["title"], "Found");
  assert!(found["address"].as_str().unwrap().ends_with("/found?q=hat"), "{found}");
  let back = call(&desk, "go", json!({ "address": "back" })).unwrap();
  assert_eq!(back["title"], "Shop");
  let wrong = call(&desk, "go", json!({ "address": "http://127.0.0.1:1/" })).unwrap_err();
  assert!(wrong.contains("ERR_"), "{wrong}");
}

#[test]
fn a_frame_of_another_site_is_reached_by_what_is_seen() {
  let (_folder, browser) = browser("agent-frame");
  let site = site_with(&PAGES);
  let (desk, page) = at_desk(&browser, &site, options());
  let theirs = site.replace("127.0.0.1", "localhost");
  let frame = format!(
    "document.body.innerHTML = '<iframe src=\"{theirs}field\" style=\"border:0;width:600px;height:300px\">'; 1"
  );
  page.eval(&frame).wait().unwrap();
  call(&desk, "wait", json!({})).unwrap();
  // Its process is led the pointer a moment after it is there.
  let written = || {
    call(&desk, "click", json!({ "x": 50, "y": 20 })).unwrap();
    call(&desk, "type", json!({ "text": "hat", "enter": true })).unwrap();
    let log = call(&desk, "log", json!({})).unwrap();
    log["log"].as_str().unwrap().contains("written hat")
  };
  assert!(within(15_000, written), "{}", call(&desk, "log", json!({})).unwrap());
}

#[test]
fn a_page_is_read_by_its_parts_and_looked_at() {
  let (_folder, browser) = browser("agent-reads");
  let site = site_with(&PAGES);
  let few = AgentOptions {
    longest: 4000,
    ..options()
  };
  let (desk, _page) = at_desk(&browser, &format!("{site}long"), few);
  let first = call(&desk, "read", json!({})).unwrap();
  let parts = first["of"].as_u64().unwrap();
  assert!(first["part"] == 1 && parts > 2, "{first}");
  let last = call(&desk, "read", json!({ "part": parts })).unwrap();
  assert!(last["text"].as_str().unwrap().contains("line 899"));
  assert!(call(&desk, "read", json!({ "part": parts + 1 })).is_err());

  let side = |whole: bool| match now(desk.call("page_look", json!({ "whole": whole }))).unwrap() {
    Answer::Picture { data, mime } => {
      assert!(mime == "image/jpeg" && data.starts_with(&[0xff, 0xd8]));
      // Of the frame's header: its height and width.
      let at = data.windows(2).position(|of| of == [0xff, 0xc0]).unwrap();
      let two = |from: usize| u16::from_be_bytes([data[at + from], data[at + from + 1]]);
      (two(7), two(5))
    }
    other => panic!("{other:?}"),
  };
  let ((width, seen), (_, whole)) = (side(false), side(true));
  assert!((1200..=1280).contains(&width) && seen == 720, "{width} × {seen}");
  assert_eq!(whole, 8000);

  let waited = |args: Value| call(&desk, "wait", args).unwrap()["is_so"].clone();
  assert_eq!(waited(json!({ "text": "line 899", "address": "/long" })), true);
  assert_eq!(waited(json!({ "gone": "line 899", "seconds": 1 })), false);
}

#[test]
fn a_desk_has_many_pages() {
  let (_folder, browser) = browser("agent-desk");
  let site = site_with(&PAGES);
  let (made, makes) = mpsc::channel();
  let opens = browser.clone();
  let many = AgentOptions {
    opens: Some(Arc::new(move |wanted| {
      let page = opens.open(&wanted.address, PageOptions::default());
      // As an app that puts every page it opens there.
      wanted.desk.put(&page);
      made.send(page.clone()).unwrap();
      wanted.reply.give(page);
    })),
    ..options()
  };
  let desk = Desk::new(many);
  assert!(call(&desk, "read", json!({})).unwrap_err().contains("no page"));

  // A window a page opens is a page of the app's, that it puts on the desk too.
  let (puts, opens) = (desk.clone(), browser.clone());
  let (keep, kept) = mpsc::channel();
  let first = browser.open(
    &site,
    PageOptions {
      on_request: Arc::new(move |request| match request {
        Request::Window { reply, .. } => {
          let page = opens.blank(PageOptions::default());
          puts.put(&page);
          let (keep, page) = (keep.clone(), page);
          // As slow as an app that makes a window for it.
          std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            reply.give(Opens::from(&page));
            keep.send(page).unwrap();
          });
          None
        }
        other => Some(other),
      }),
      ..Default::default()
    },
  );
  assert_eq!((desk.put(&first), desk.put(&first)), (1, 1));
  call(&desk, "wait", json!({})).unwrap();
  let link = node(&desk, 1, "Elsewhere");
  let pressed = call(&desk, "click", json!({ "node": link })).unwrap();
  assert_eq!(pressed["opened"][0]["page"], 2, "{pressed}");
  assert!(pressed["waits_for"].is_null(), "{pressed}");
  let theirs = kept.recv_timeout(Duration::from_secs(5)).unwrap();
  assert_eq!(
    call(&desk, "wait", json!({ "page": 2, "text": "elsewhere" })).unwrap()["is_so"],
    true
  );

  let unsaid = call(&desk, "read", json!({})).unwrap_err();
  assert!(unsaid.contains("which `page`") && unsaid.contains("Other"), "{unsaid}");
  let opened = call(&desk, "open", json!({ "address": format!("{site}found") })).unwrap();
  assert_eq!((&opened["page"], &opened["title"]), (&json!(3), &json!("Found")));
  assert!(
    call(&desk, "close", json!({ "page": 1 }))
      .unwrap_err()
      .contains("app's")
  );
  assert_eq!(
    call(&desk, "close", json!({ "page": 3 })).unwrap(),
    json!({ "closed": 3 })
  );
  assert!(makes.recv().unwrap().close_wanted().get_untracked());
  assert!(
    call(&desk, "read", json!({ "page": 3 }))
      .unwrap_err()
      .contains("no page 3")
  );

  // The desk keeps no page of the app's open.
  drop(theirs);
  assert!(within(2000, || desk.pages().len() == 1));
  desk.take(&first);
  assert_eq!(call(&desk, "list", json!({})).unwrap(), json!({ "pages": [] }));
}

#[test]
fn a_dialog_is_told_of_and_answered() {
  let (_folder, browser) = browser("agent-dialog");
  let (desk, page) = at_desk(&browser, &site_with(&PAGES), options());
  let none = call(&desk, "answer", json!({ "accept": true })).unwrap_err();
  assert!(none.contains("no dialog"), "{none}");
  let remove = node(&desk, 1, "Remove");
  let from = Instant::now();
  let asked = call(&desk, "click", json!({ "node": remove })).unwrap();
  assert_eq!(
    (&asked["waits_for"]["dialog"], &asked["waits_for"]["text"]),
    (&json!("confirm"), &json!("Sure?"))
  );
  assert_eq!(
    call(&desk, "read", json!({})).unwrap()["waits_for"]["dialog"],
    "confirm"
  );
  assert!(from.elapsed() < Duration::from_secs(4), "{:?}", from.elapsed());
  let answered = call(&desk, "answer", json!({ "accept": true })).unwrap();
  assert!(answered["waits_for"].is_null(), "{answered}");
  assert_eq!(said(&page), "yes");
}

#[test]
fn a_page_that_hangs_can_be_left() {
  let (_folder, browser) = browser("agent-hangs");
  let mut quick = options();
  quick.settle.limit = Duration::from_secs(1);
  let site = site_with(&PAGES);
  let (desk, page) = at_desk(&browser, &site, quick);
  let nag = node(&desk, 1, "Nag");
  let nagged = call(&desk, "click", json!({ "node": nag })).unwrap();
  assert_eq!(nagged["waits_for"]["text"], "again");
  let again = call(&desk, "answer", json!({ "accept": true })).unwrap();
  assert_eq!(again["waits_for"]["text"], "again");
  let off = call(&desk, "go", json!({ "address": site })).unwrap();
  assert!(off["waits_for"].is_null(), "{off}");
  let there = || call(&desk, "wait", json!({ "seconds": 1 })).unwrap()["settled"] == true;
  assert!(within(10_000, there), "its dialogs go on");
  let hang = node(&desk, 1, "Hang");
  let from = Instant::now();
  let hung = call(&desk, "click", json!({ "node": hang })).unwrap();
  assert_eq!(hung["still_busy"], true);
  assert!(from.elapsed() < Duration::from_secs(4), "{:?}", from.elapsed());
  // The first is a call of the page's own, which it may not take; the page is known to hang a while after.
  let left = || {
    let _ = call(&desk, "go", json!({ "address": format!("{site}found") }));
    page.title().get_untracked() == "Found"
  };
  assert!(within(30_000, left));
}

#[test]
fn the_app_says_what_an_agent_may() {
  let (_folder, browser) = browser("agent-rights");
  let site = site_with(&PAGES);
  let (known, _page) = desk_with(&browser, &site, AgentOptions::default());
  let names: Vec<_> = known.tools().into_iter().map(|spec| spec.name).collect();
  for hidden in [
    "page_eval",
    "page_cookies",
    "page_storage",
    "page_cdp",
    "page_open",
    "page_close",
  ] {
    assert!(!names.iter().any(|name| name == hidden), "{hidden}");
  }
  assert!(
    call(&known, "eval", json!({ "script": "1" }))
      .unwrap_err()
      .contains("no tool")
  );

  let host = site.trim_end_matches('/');
  let rules = format!(r#"[{{"sites":"{host}","right":"agent:read","allowed":true}}]"#);
  let (asked, asks) = mpsc::channel();
  let options = AgentOptions::by(&Rules::from_json(&rules).unwrap(), move |question, page| {
    asked.send((question.right.clone(), page.is_some())).unwrap();
    question.refuse(Lasts::Run);
  });
  let (desk, _page) = desk_with(&browser, &site, options);
  call(&desk, "read", json!({})).unwrap();
  assert!(asks.try_recv().is_err());
  for _ in 0..2 {
    let refused = call(&desk, "key", json!({ "key": "Enter" })).unwrap_err();
    assert!(refused.contains("not allow"), "{refused}");
  }
  assert_eq!(
    asks.try_iter().count(),
    1,
    "what is refused for the session is asked once"
  );
}

fn desk_with(browser: &Browser, address: &str, options: AgentOptions) -> (Desk, WebPage) {
  let desk = Desk::new(options);
  let page = browser.open(address, PageOptions::default());
  desk.put(&page);
  let from = Instant::now();
  while page.title().get_untracked() != "Shop" && from.elapsed() < Duration::from_secs(10) {
    std::thread::sleep(Duration::from_millis(20));
  }
  (desk, page)
}

#[derive(Clone)]
struct Shown(Signal<Option<WebPage>>);

impl PartialEq for Shown {
  fn eq(&self, other: &Self) -> bool {
    self.0.id() == other.0.id()
  }
}

impl DevtoolsInspectable for Shown {}

struct Root;

impl Component for Root {
  type Props = Shown;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let page = ctx.props::<Shown>().0.get();
    lurq::components::Row::new()
      .size(1280.0, 760.0)
      .with_children(page.map(|page| Element::from(WebView::new(&page))))
  }
}

fn stage_of(page: &WebPage) -> (Stage, Signal<Option<WebPage>>) {
  let shown = Signal::new(Some(page.clone()));
  let (mut app, mut tree) = (App::new(), Tree::new());
  tree.mount_root::<Root>(&mut app, Shown(shown.clone()));
  let mut stage = Stage::new(app, tree);
  stage.until("the page is seen", |_| {
    (page.eval("innerWidth").wait() == Ok(json!(1280))).then_some(())
  });
  (stage, shown)
}

/// What a tool says, while the window lives on.
fn meanwhile(desk: &Desk, tool: &str, args: Value) -> mpsc::Receiver<(Result<Value, String>, Instant)> {
  let (told, says) = mpsc::channel();
  let (desk, tool) = (desk.clone(), tool.to_owned());
  std::thread::spawn(move || {
    let answer = call(&desk, &tool, args);
    let _ = told.send((answer, Instant::now()));
  });
  says
}

fn came(
  stage: &mut Stage,
  says: &mpsc::Receiver<(Result<Value, String>, Instant)>,
) -> (Result<Value, String>, Instant) {
  stage.until("the tool answers", |_| says.try_recv().ok())
}

#[test]
fn a_person_comes_first() {
  let (_folder, browser) = browser("agent-person");
  let mut patient = options();
  patient.rest = Duration::from_millis(1200);
  patient.patience = Duration::from_secs(4);
  let (desk, page) = at_desk(&browser, &site_with(&PAGES), patient);
  let (mut stage, _shown) = stage_of(&page);
  let far = node(&desk, 1, "Far");

  let first = meanwhile(&desk, "scroll", json!({ "down": 1 }));
  assert!(came(&mut stage, &first).0.unwrap()["person_was_here"].is_null());
  stage.press(900.0, 400.0, MouseButton::Left);
  let pressed = Instant::now();
  let (answer, at) = {
    let says = meanwhile(&desk, "click", json!({ "node": far }));
    came(&mut stage, &says)
  };
  assert!(at - pressed > Duration::from_millis(1200), "{:?}", at - pressed);
  assert_eq!(answer.unwrap()["person_was_here"], true);
  assert_eq!(said(&page), "far");
  assert_eq!(page.at_work().get_untracked(), AtWork::Agent);

  // Taken over by the button over the page: nothing is done there, and all is still read.
  page
    .eval("downs = 0; addEventListener('mousedown', () => downs++, true)")
    .wait()
    .unwrap();
  stage.press_what_says("Take over");
  stage.until("it is the person's", |_| {
    (page.at_work().get_untracked() == AtWork::Person).then_some(())
  });
  let read = meanwhile(&desk, "read", json!({}));
  assert!(came(&mut stage, &read).0.is_ok());
  assert_eq!(
    page.eval("downs").wait().unwrap(),
    0,
    "the page under the button is pressed too"
  );
  let refused = meanwhile(&desk, "click", json!({ "node": far }));
  let refused = came(&mut stage, &refused).0.unwrap_err();
  assert!(refused.contains("a person is working"), "{refused}");
  let waits = meanwhile(&desk, "click", json!({ "node": far }));
  stage.press_what_says("Let the agent go on");
  came(&mut stage, &waits).0.unwrap();

  let asked = meanwhile(&desk, "ask_person", json!({ "text": "Sign in, please" }));
  stage.until("it asks", |stage| stage.says("Sign in, please"));
  stage.press_what_says("Done");
  assert_eq!(came(&mut stage, &asked).0.unwrap()["done"], true);
}

#[test]
fn an_agent_works_in_a_page_nobody_sees() {
  let (_folder, browser) = browser("agent-unseen");
  let (desk, page) = at_desk(&browser, &site_with(&PAGES), options());
  let (mut stage, shown) = stage_of(&page);
  shown.set(None);
  let state = || page.eval("document.visibilityState").wait().unwrap();
  // What the agent did so far has kept it awake a while.
  let from = Instant::now();
  while state() != "hidden" {
    stage.pass();
    std::thread::sleep(Duration::from_millis(100));
    assert!(from.elapsed() < Duration::from_secs(12), "it is never hidden");
  }
  let buy = node(&desk, 1, "Buy");
  call(&desk, "click", json!({ "node": buy })).unwrap();
  assert_eq!((said(&page).as_str(), state()), ("bought", json!("visible")));
  assert!(matches!(
    now(desk.call("page_look", json!({}))),
    Ok(Answer::Picture { .. })
  ));
  // A dialog waits for the agent, though its page went from sight meanwhile.
  shown.set(Some(page.clone()));
  let remove = node(&desk, 1, "Remove");
  let asked = meanwhile(&desk, "click", json!({ "node": remove }));
  assert_eq!(came(&mut stage, &asked).0.unwrap()["waits_for"]["dialog"], "confirm");
  stage.until("the dialog is drawn", |stage| stage.says("Sure?"));
  shown.set(None);
  for _ in 0..10 {
    stage.pass();
    std::thread::sleep(Duration::from_millis(20));
  }
  call(&desk, "answer", json!({ "accept": true })).unwrap();
  assert_eq!(said(&page), "yes");
  let nobody = call(&desk, "ask_person", json!({ "text": "Sign in", "seconds": 1 })).unwrap_err();
  assert!(nobody.contains("nobody"), "{nobody}");
  assert_eq!(page.at_work().get_untracked(), AtWork::NoAgent);
}
