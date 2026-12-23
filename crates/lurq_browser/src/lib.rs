//! A page of the installed Chromium as a lurq component.
#![cfg(windows)]

#[cfg(feature = "mcp")]
pub mod agent;
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
mod menu;
mod view;

use std::{
  os::windows::io::IntoRawHandle,
  sync::{Arc, Mutex},
};

use lurq::{
  core::{Signal, SignalValue},
  images::{CardFrame, CardFrames, CardFramesWay, CardSurface, ImageData, NativeImageData, card_frames_adapter},
  node::CursorIcon,
};
pub use lurq_browser_engine::{
  Area, At, Cookie, Data, Dialog, End, EngineOptions, Entries, Entry, Error, Fault, FrameStats, Items, Journal,
  JournalOptions, Lasts, Level, Listening, MenuFor, MenuItem, MenuKind, OnRequest, Opens, Otherwise, PageOptions,
  Pending, Permission, Profile, ProfileData, Question, Reply, Request, Right, Rule, Rules, SameSite, SignIn, Site,
  Sites, Snapshot, What,
};
use lurq_browser_engine::{Engine, Frame, FrameSink, Page, PageEvent};
pub use menu::PageMenu;
pub use view::{WebView, WebViewHost};
use windows::Win32::{
  Foundation::{HWND, POINT},
  Graphics::Gdi::ClientToScreen,
  UI::HiDpi::GetDpiForWindow,
};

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
    options: PageOptions,
    make: impl FnOnce(&Engine, PageOptions, Arc<Sink>, Hears) -> Page,
  ) -> WebPage {
    let said = Said::new(address);
    let sink = Arc::new(Sink {
      shown_in: Mutex::default(),
      frames: Mutex::default(),
      picture: Signal::new(None),
    });
    let (told, data) = (said.clone(), self.data(&options.profile));
    let page = make(
      &self.0,
      options,
      Arc::clone(&sink),
      Box::new(move |event| told.hear(event)),
    );
    WebPage(Arc::new(Opened { page, sink, said, data }))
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
}

impl PartialEq for WebPage {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

impl WebPage {
  pub fn go(&self, address: &str) {
    self.0.page.go(address);
  }

  pub fn back(&self) {
    self.0.page.back();
  }

  pub fn forward(&self) {
    self.0.page.forward();
  }

  pub fn reload(&self) {
    self.0.page.reload();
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

  /// A script closed its window, as a sign-in does once it is done: whoever shows the page lets it go.
  pub fn close_wanted(&self) -> &Signal<bool> {
    &self.0.said.close_wanted
  }

  /// Something of the page is to take the whole screen: the app has the page take the window, and the window the
  /// screen.
  pub fn full_screen(&self) -> &Signal<bool> {
    &self.0.said.full_screen
  }

  pub fn failed(&self) -> &Signal<Option<String>> {
    &self.0.said.failed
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

  /// A point of the page, as `MenuFor::at` is, in the logical pixels of the window that shows it: where an app opens a
  /// menu of its own.
  pub fn in_window(&self, (x, y): (i32, i32)) -> (f32, f32) {
    let scale = self.0.sink.scale() as f32;
    let shown = *self.0.sink.shown_in.lock().unwrap();
    let (left, top) = shown.map_or((0.0, 0.0), |shown| (shown.x, shown.y));
    (left + x as f32 / scale, top + y as f32 / scale)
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
  failed: Signal<Option<String>>,
  cursor: Signal<CursorIcon>,
  close_wanted: Signal<bool>,
  full_screen: Signal<bool>,
}

/// `set` renders the readers even when the value is equal.
fn tell<T: SignalValue + PartialEq + Clone + Send + Sync + 'static>(signal: &Signal<T>, value: T) {
  if signal.with_untracked(|now| *now != value) {
    signal.set(value);
  }
}

impl Said {
  fn new(address: &str) -> Self {
    Self {
      address: Signal::new(address.to_owned()),
      title: Signal::new(String::new()),
      loading: Signal::new(true),
      back: Signal::new(false),
      forward: Signal::new(false),
      failed: Signal::new(None),
      cursor: Signal::new(CursorIcon::Default),
      close_wanted: Signal::new(false),
      full_screen: Signal::new(false),
    }
  }

  fn hear(&self, event: PageEvent) {
    match event {
      PageEvent::Address(address) => tell(&self.address, address),
      PageEvent::Title(title) => tell(&self.title, title),
      PageEvent::Loading(loading) => tell(&self.loading, loading),
      PageEvent::History { back, forward } => {
        tell(&self.back, back);
        tell(&self.forward, forward);
      }
      PageEvent::Cursor(cursor) => tell(&self.cursor, view::cursor(cursor)),
      PageEvent::CloseWanted => tell(&self.close_wanted, true),
      PageEvent::FullScreen(full) => tell(&self.full_screen, full),
      PageEvent::Failed(why) => tell(&self.failed, Some(why)),
      _ => {}
    }
  }
}

/// The window's handle, and the box in it in logical pixels.
#[derive(Clone, Copy)]
struct ShownIn {
  window: isize,
  x: f32,
  y: f32,
  width: f32,
  height: f32,
}

struct Sink {
  shown_in: Mutex<Option<ShownIn>>,
  frames: Mutex<Option<CardFrames>>,
  picture: Signal<Option<ImageData>>,
}

impl FrameSink for Sink {
  fn size(&self) -> Option<(u32, u32)> {
    let ShownIn { width, height, .. } = (*self.shown_in.lock().unwrap())?;
    let scale = self.scale();
    let side = |length: f32| (f64::from(length) * scale).ceil() as u32;
    (width > 0.0 && height > 0.0).then(|| (side(width), side(height)))
  }

  fn scale(&self) -> f64 {
    let window = self.shown_in.lock().unwrap().map_or(0, |shown| shown.window);
    match unsafe { GetDpiForWindow(HWND(window as _)) } {
      0 => 1.0,
      dpi => f64::from(dpi) / 96.0,
    }
  }

  fn adapter(&self) -> Option<(u32, i32)> {
    card_frames_adapter()
  }

  fn place(&self) -> Option<(i32, i32)> {
    let ShownIn { window, x, y, .. } = (*self.shown_in.lock().unwrap())?;
    let scale = self.scale();
    let side = |length: f32| (f64::from(length) * scale).round() as i32;
    let mut at = POINT { x: side(x), y: side(y) };
    unsafe { ClientToScreen(HWND(window as _), &mut at) }
      .as_bool()
      .then_some((at.x, at.y))
  }

  fn show(&self, frame: Frame) {
    let shown = CardFrame::of(frame.texture).ready_at(frame.ready).lease(frame.lease);
    let mut frames = self.frames.lock().unwrap();
    let Some(given) = frame.textures else {
      if let Some(frames) = &*frames {
        frames.show(shown);
      }
      return;
    };
    let surfaces = given
      .textures
      .into_iter()
      .map(|handle| CardSurface::Rgba(handle.into_raw_handle() as isize))
      .collect();
    // SAFETY: the handles are of shared textures of one size and of a fence, and are given away.
    let new = unsafe { CardFrames::with_fence(surfaces, given.fence.into_raw_handle() as isize) };
    new.show(shown);
    *frames = Some(new.clone());
    drop(frames);
    let (width, height) = frame.size;
    self
      .picture
      .set(Some(NativeImageData::from_card_frames(width, height, new).image_data()));
  }
}
