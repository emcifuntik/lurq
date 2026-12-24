//! A page of the installed Chromium as a lurq component.
#![cfg(windows)]

pub mod agent;
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
mod hands;
mod life;
mod over;
mod sink;
mod view;

use std::sync::{Arc, Mutex};

pub use hands::AtWork;
use hands::Hands;
pub use life::Life;
use lurq::{
  core::{Signal, SignalValue},
  images::CardFramesWay,
};
pub use lurq_browser_engine::{
  Area, At, Cause, Cookie, Crash, Data, Dialog, End, EngineOptions, Entries, Entry, Error, Fault, FrameStats, Items,
  Journal, JournalOptions, Lasts, Level, ListItem, Listening, MenuFor, MenuItem, MenuKind, Modifiers, OnRequest, Opens,
  Otherwise, PageOptions, Part, Pending, Permission, PickerFor, PickerKind, Profile, ProfileData, Question, Reply,
  Request, Revive, Right, Rule, Rules, SameSite, Settle, Settled, SignIn, Site, Sites, Snapshot, Suggestion, Unseen,
  Watch, What,
};
use lurq_browser_engine::{Engine, FrameSink, Input, Key, Page, PageEvent};
use over::Over;
use sink::Sink;
pub use view::{WebView, WebViewHost};

#[derive(Clone)]
pub struct Browser(Engine);

impl Browser {
  pub fn start(options: EngineOptions) -> Result<Self, Error> {
    Engine::start(options).map(Self)
  }

  /// What a profile has, with no page of it open.
  pub fn data(&self, profile: &Profile) -> ProfileData {
    self.0.data(profile)
  }

  pub fn open(&self, address: &str, options: PageOptions) -> WebPage {
    self.page(address, options, |engine, options, sink, hears| {
      engine.open(address, options, sink, hears)
    })
  }

  /// A page that goes nowhere yet, for one that asks for a window: `reply.give((&page).into())`. The two are of one
  /// profile.
  pub fn blank(&self, options: PageOptions) -> WebPage {
    self.page("", options, |engine, options, sink, hears| {
      engine.blank(options, sink, hears)
    })
  }

  fn page(
    &self,
    address: &str,
    mut options: PageOptions,
    make: impl FnOnce(&Engine, PageOptions, Arc<Sink>, Hears) -> Page,
  ) -> WebPage {
    let (over, sink) = (Over::new(), Arc::new(Sink::new()));
    let said = Said::new(address, over.clone());
    let (told, data) = (said.clone(), self.data(&options.profile));
    let (asks, drawn, shown) = (options.on_request, over.clone(), Arc::clone(&sink));
    options.on_request = Arc::new(move |request| {
      let left = asks(request)?;
      // Where nobody can answer, a page is not to wait.
      match shown.is_in_a_view() || drawn.is_agents(&left) {
        true => drawn.show(left),
        false => Some(left),
      }
    });
    let page = make(
      &self.0,
      options,
      Arc::clone(&sink),
      Box::new(move |event| told.hear(event)),
    );
    WebPage(Arc::new(Opened {
      page,
      sink,
      said,
      data,
      over,
      hands: Hands::new(),
      stands: Mutex::default(),
    }))
  }
}

type Hears = Box<dyn Fn(PageEvent) + Send + Sync>;

impl From<&WebPage> for Opens {
  fn from(page: &WebPage) -> Self {
    Self::In(page.0.page.clone())
  }
}

/// Its signals belong to no component, so only those that read them render.
#[derive(Clone)]
pub struct WebPage(Arc<Opened>);

struct Opened {
  page: Page,
  sink: Arc<Sink>,
  said: Said,
  data: ProfileData,
  over: Over,
  hands: Hands,
  stands: Mutex<Option<view::Stands>>,
}

impl PartialEq for WebPage {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

impl WebPage {
  pub fn go(&self, address: &str) {
    self.0.over.clear();
    self.0.page.go(address);
  }

  pub fn back(&self) {
    self.0.over.clear();
    self.0.page.back();
  }

  pub fn forward(&self) {
    self.0.over.clear();
    self.0.page.forward();
  }

  /// Brings a page that crashed back.
  pub fn reload(&self) {
    self.0.over.clear();
    self.0.page.reload();
  }

  /// Stops what loads, and a script that never ends.
  pub fn stop(&self) {
    self.0.page.stop();
  }

  pub fn address(&self) -> &Signal<String> {
    &self.0.said.address
  }

  pub fn title(&self) -> &Signal<String> {
    &self.0.said.title
  }

  pub fn loading(&self) -> &Signal<bool> {
    &self.0.said.loading
  }

  pub fn can_go_back(&self) -> &Signal<bool> {
    &self.0.said.back
  }

  pub fn can_go_forward(&self) -> &Signal<bool> {
    &self.0.said.forward
  }

  /// A script closed its window, as a sign-in does once it is done, or an agent the page it opened: whoever shows the
  /// page lets it go.
  pub fn close_wanted(&self) -> &Signal<bool> {
    &self.0.said.close_wanted
  }

  /// Something of the page is to take the whole screen: the app has the page take the window, and the window the
  /// screen.
  pub fn full_screen(&self) -> &Signal<bool> {
    &self.0.said.full_screen
  }

  /// Whether it is awake, asleep, stuck, crashed, or could not be made. Its view says so, with what to do.
  pub fn life(&self) -> &Signal<Life> {
    &self.0.said.life
  }

  /// What the processes that show the page take, in bytes. Pages of one site may be in one process, which is then of
  /// each.
  pub fn memory(&self) -> Pending<u64> {
    self.0.page.memory()
  }

  /// The value of the last expression, a promise's once it is kept. What the script throws is an error.
  pub fn eval(&self, script: &str) -> Pending<serde_json::Value> {
    self.0.page.eval(script)
  }

  /// Any method of the DevTools protocol.
  pub fn cdp(&self, method: &str, params: serde_json::Value) -> Pending<serde_json::Value> {
    self.0.page.cdp(method, params)
  }

  /// What `PageOptions::journal` has it keep.
  pub fn journal(&self) -> &Journal {
    self.0.page.journal()
  }

  /// What its profile has: its cookies, the storage of any site.
  pub fn data(&self) -> &ProfileData {
    &self.0.data
  }

  /// What the site it is at keeps, read apart from its scripts.
  pub fn storage(&self, area: Area) -> Pending<Items> {
    self.0.page.storage(area)
  }

  /// An item with no value is removed.
  pub fn change_storage(&self, area: Area, changes: impl IntoIterator<Item = (String, Option<String>)>) -> Pending<()> {
    self.0.page.change_storage(area, changes)
  }

  pub fn on_cdp(&self, event: &str, told: impl Fn(serde_json::Value) + Send + 'static) {
    self.0.page.on_cdp(event, told);
  }

  /// `Card` where lurq draws from the very textures the page was captured in.
  pub fn frames_way(&self) -> Option<CardFramesWay> {
    self.0.sink.frames.lock().unwrap().as_ref()?.way()
  }

  /// Has the person decide, over the page: what `AgentOptions::by` asks, for one. Where no view shows it, it is
  /// refused.
  pub fn ask(&self, question: Question) {
    if self.0.sink.is_in_a_view() {
      self.0.over.show(Request::Question(question));
    }
  }

  pub(crate) fn scale(&self) -> f64 {
    self.0.sink.scale()
  }

  /// A point of the page, as `MenuFor::at` is, in the logical pixels of the window that shows it: where an app opens a
  /// menu of its own.
  pub fn in_window(&self, (x, y): (i32, i32)) -> (f32, f32) {
    let scale = self.0.sink.scale() as f32;
    let shown = *self.0.sink.shown_in.lock().unwrap();
    let (left, top) = shown.map_or((0.0, 0.0), |shown| (shown.x, shown.y));
    (left + x as f32 / scale, top + y as f32 / scale)
  }

  /// Watches what comes of what is done from here on: `page.watch()`, then the act, then `settled`.
  pub fn watch(&self) -> Watch {
    self.0.page.watch()
  }

  /// `Enter`, or `a` with `KeyA` for its place on the keyboard.
  pub fn press_key(&self, key: &str, code: &str, modifiers: Modifiers) {
    for down in [true, false] {
      self.0.page.input(Input::Key(Key {
        key: key.to_owned(),
        code: code.to_owned(),
        down,
        modifiers,
      }));
    }
  }

  pub fn frame_stats(&self) -> FrameStats {
    self.0.page.frame_stats()
  }
}

#[derive(Clone)]
struct Said {
  address: Signal<String>,
  title: Signal<String>,
  loading: Signal<bool>,
  back: Signal<bool>,
  forward: Signal<bool>,
  life: Signal<Life>,
  /// An `IDC_*` number.
  cursor: Signal<u32>,
  close_wanted: Signal<bool>,
  full_screen: Signal<bool>,
  over: Over,
}

/// `set` renders the readers even when the value is equal.
fn tell<T: SignalValue + PartialEq + Clone + Send + Sync + 'static>(signal: &Signal<T>, value: T) {
  if signal.with_untracked(|now| *now != value) {
    signal.set(value);
  }
}

impl Said {
  fn new(address: &str, over: Over) -> Self {
    Self {
      address: Signal::new(address.to_owned()),
      title: Signal::new(String::new()),
      loading: Signal::new(true),
      back: Signal::new(false),
      forward: Signal::new(false),
      life: Signal::new(Life::Awake),
      cursor: Signal::new(view::ARROW),
      close_wanted: Signal::new(false),
      full_screen: Signal::new(false),
      over,
    }
  }

  fn hear(&self, event: PageEvent) {
    match event {
      PageEvent::Address(address) => tell(&self.address, address),
      PageEvent::Title(title) => tell(&self.title, title),
      PageEvent::Loading(loading) => {
        if loading {
          self.over.clear();
        }
        tell(&self.loading, loading);
      }
      PageEvent::Document => self.over.begin(),
      PageEvent::History { back, forward } => {
        tell(&self.back, back);
        tell(&self.forward, forward);
      }
      PageEvent::Cursor(cursor) => tell(&self.cursor, cursor),
      PageEvent::CloseWanted => tell(&self.close_wanted, true),
      PageEvent::FullScreen(full) => tell(&self.full_screen, full),
      PageEvent::Life(life) => {
        let life = life.into();
        if matches!(life, Life::Crashed(_) | Life::Failed(_)) {
          tell(&self.cursor, view::ARROW);
          tell(&self.full_screen, false);
          self.over.begin();
        }
        tell(&self.life, life);
      }
      _ => {}
    }
  }
}
