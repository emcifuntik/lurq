//! Pages of the installed Chromium (WebView2 on Windows), drawn into textures shared by handle.
#![cfg(windows)]

use std::{os::windows::io::OwnedHandle, sync::Arc};

mod data;
mod error;
mod input;
mod journal;
mod life;
mod pending;
mod request;
mod rules;
mod settle;
mod site;
mod win;

pub use data::{Area, Cookie, Data, Items, Profile, ProfileData, SameSite, Snapshot};
pub use error::Error;
pub use input::{Button, Dragged, Finger, Input, Key, Modifiers, Mouse};
pub use journal::{At, End, Entries, Entry, Journal, JournalOptions, Level, Listening, What};
pub use life::{Cause, Crash, Life, Part, Revive, Unseen};
pub use pending::Pending;
pub use request::{
  Dialog, Fault, ListItem, MenuFor, MenuItem, MenuKind, Opens, Permission, PickerFor, PickerKind, Reply, Request,
  SignIn, Suggestion,
};
pub use rules::{Lasts, Otherwise, Question, Right, Rule, Rules, Sites};
use serde_json::Value;
pub use settle::{Settle, Settled};
pub use site::Site;
pub use win::{Engine, InWindow, Lease, Page, StaysAwake, Watch};

/// The page looks at it anew after `Page::look`.
pub trait FrameSink: Send + Sync + 'static {
  /// `None` where nobody sees the page: once it was seen, it is as `PageOptions::unseen` says.
  fn size(&self) -> Option<(u32, u32)>;
  /// Physical pixels per CSS pixel.
  fn scale(&self) -> f64;
  /// The card that draws the frames, by its LUID.
  fn adapter(&self) -> Option<(u32, i32)>;
  fn show(&self, frame: Frame);
  /// Where on the screen the page's top left corner is, in physical pixels: a `<select>`'s list opens by it.
  fn place(&self) -> Option<(i32, i32)> {
    None
  }
}

pub struct Frame {
  pub size: (u32, u32),
  /// Every texture frames come in now, given when there is one more: the numbers of those before do not change.
  pub textures: Option<Textures>,
  /// The number of the frame's texture.
  pub texture: usize,
  /// The frame is written once the fence reaches the value.
  pub ready: u64,
  pub lease: Lease,
}

/// `B8G8R8A8_UNORM` textures of Direct3D 11 and their fence, shared by NT handles.
pub struct Textures {
  pub textures: Vec<OwnedHandle>,
  pub fence: OwnedHandle,
}

/// Runs on the browser's thread and must not block: a request is answered later from another. What it gives back is
/// answered as `Request::by_default` does.
pub type OnRequest = Arc<dyn Fn(Request) -> Option<Request> + Send + Sync>;

#[derive(Clone)]
pub struct PageOptions {
  pub profile: Profile,
  /// One that holds the page it is of keeps the page open for good.
  pub on_request: OnRequest,
  /// Run in each document before its own.
  pub start_scripts: Vec<String>,
  pub runs_scripts: bool,
  pub user_agent: Option<String>,
  pub zoom: f64,
  pub muted: bool,
  /// Red, green and blue under a page that has no color of its own.
  pub background: [u8; 3],
  /// At most as many frames a second; before Windows 11 24H2 it does nothing.
  pub frame_rate: Option<f64>,
  pub journal: JournalOptions,
  /// The browser opens its own lists and pickers, in windows of the system's, and asks the app for none
  /// (`Request::List`, `Request::Picker`).
  pub system_pickers: bool,
  /// What was typed in fields is kept in the profile, and offered again in a window of the system's.
  pub autofill: bool,
  pub unseen: Unseen,
  pub revive: Revive,
}

impl Default for PageOptions {
  fn default() -> Self {
    Self {
      profile: Profile::default(),
      on_request: Arc::new(Some),
      start_scripts: Vec::new(),
      runs_scripts: true,
      user_agent: None,
      zoom: 1.0,
      muted: false,
      background: [255; 3],
      frame_rate: None,
      journal: JournalOptions::default(),
      system_pickers: false,
      autofill: false,
      unseen: Unseen::default(),
      revive: Revive::default(),
    }
  }
}

#[derive(Clone, Debug, Default)]
pub struct EngineOptions {
  /// Every profile is in it, and none of the person's own browser. The app must be able to write there.
  pub folder: std::path::PathBuf,
  /// `--remote-debugging-port` lets any program on the machine drive the browser.
  pub switches: String,
  /// Of the browser's own words and of `Accept-Language`, as `uk` or `en-US`; the system's where it is empty.
  pub language: String,
  /// So many of the pages that nobody sees may be awake at once, of those that may sleep (`Unseen::Asleep`). The one
  /// used longest ago sleeps first. With `None` only time puts them to sleep.
  pub awake: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PageEvent {
  /// It takes what it is asked: once it is made, and again where it was made anew after its browser fell.
  Ready,
  Life(Life),
  Address(String),
  Title(String),
  Loading(bool),
  /// Another document is in the page, and its scripts are about to run.
  Document,
  History {
    back: bool,
    forward: bool,
  },
  /// An `IDC_*` number.
  Cursor(u32),
  /// A script closed its window, as a sign-in does once it is done. The page stays until it is let go of.
  CloseWanted,
  FullScreen(bool),
}

pub(crate) type CdpResult = Result<Value, Error>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
  pub captured: u64,
  pub shown: u64,
}
