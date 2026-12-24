use std::{fmt, path::PathBuf};

use crate::{Page, Pending, Question, pending::pending};

/// Answered from any thread, now or later. Dropped, it refuses.
pub struct Reply<T>(Option<Box<dyn FnOnce(Option<T>) + Send>>);

impl<T> Reply<T> {
  pub fn new(answered: impl FnOnce(Option<T>) + Send + 'static) -> Self {
    Self(Some(Box::new(answered)))
  }

  pub fn give(mut self, answer: T) {
    if let Some(answered) = self.0.take() {
      answered(Some(answer));
    }
  }

  pub fn refuse(self) {}
}

impl<T: Send + 'static> Reply<T> {
  /// A reply to give away, and what comes of it: `None` where it is refused.
  pub fn later() -> (Self, Pending<Option<T>>) {
    let (promise, answer) = pending();
    (Self::new(move |given| promise.keep(Ok(given))), answer)
  }
}

impl Reply<()> {
  pub fn allow(self) {
    self.give(());
  }
}

impl<T> Drop for Reply<T> {
  fn drop(&mut self) {
    if let Some(answered) = self.0.take() {
      answered(None);
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Permission {
  Microphone,
  Camera,
  Location,
  Notifications,
  Sensors,
  ReadClipboard,
  ManyDownloads,
  Files,
  Autoplay,
  LocalFonts,
  Midi,
  WindowManagement,
  Other,
}

impl Permission {
  pub const ALL: [Self; 13] = [
    Self::Microphone,
    Self::Camera,
    Self::Location,
    Self::Notifications,
    Self::Sensors,
    Self::ReadClipboard,
    Self::ManyDownloads,
    Self::Files,
    Self::Autoplay,
    Self::LocalFonts,
    Self::Midi,
    Self::WindowManagement,
    Self::Other,
  ];

  /// For a file and a tool, not for a person.
  pub fn name(self) -> &'static str {
    match self {
      Self::Microphone => "microphone",
      Self::Camera => "camera",
      Self::Location => "location",
      Self::Notifications => "notifications",
      Self::Sensors => "sensors",
      Self::ReadClipboard => "read-clipboard",
      Self::ManyDownloads => "many-downloads",
      Self::Files => "files",
      Self::Autoplay => "autoplay",
      Self::LocalFonts => "local-fonts",
      Self::Midi => "midi",
      Self::WindowManagement => "window-management",
      Self::Other => "other",
    }
  }
}

/// Where a page that asks for a window is let go.
#[derive(Clone, Debug, PartialEq)]
pub enum Opens {
  /// The page that asked goes there itself, and knows of no window.
  Here,
  /// A page made with `Engine::blank`, of the same profile. The two know of each other, as a sign-in in a window needs.
  In(Page),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
  Alert,
  Confirm,
  Prompt,
  /// The page is left with something unsaved in it; its text is the browser's.
  Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
  Expired,
  /// It is another site's.
  WrongName,
  /// No one this machine trusts gave it.
  Untrusted,
  Revoked,
  Other,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SignIn {
  pub user: String,
  pub password: String,
}

impl fmt::Debug for SignIn {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("SignIn")
  }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuKind {
  Command,
  Checked(bool),
  Separator,
  Submenu(Vec<MenuItem>),
}

/// A command the browser offers where the pointer is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
  pub id: i32,
  /// The same in every language: `copy`, `paste`, `saveImageAs`.
  pub name: String,
  /// In the browser's own language: an app with words of its own goes by the name.
  pub label: String,
  pub shortcut: String,
  pub enabled: bool,
  pub kind: MenuKind,
}

/// What a menu is asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuFor {
  /// In physical pixels of the page.
  pub at: (i32, i32),
  pub link: Option<String>,
  /// An image, a video or a sound.
  pub source: Option<String>,
  pub selection: Option<String>,
  pub editable: bool,
}

/// An option of a `<select>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
  /// Among all the options, those not shown too: what the list is answered with.
  pub number: usize,
  pub label: String,
  pub group: Option<String>,
  pub enabled: bool,
  /// A line is before it.
  pub parted: bool,
}

/// Of a `<datalist>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
  pub value: String,
  /// Where the page says more of it.
  pub label: Option<String>,
}

/// A value is written as HTML writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerKind {
  /// `2026-12-24`
  Date,
  /// `2026-12`
  Month,
  /// `2026-W52`
  Week,
  /// `13:30`, with seconds where the page's step has them.
  Time,
  /// `2026-12-24T13:30`
  DateTime,
  /// `#ff8800`
  Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PickerFor {
  /// The field, in physical pixels of the page: x, y, width and height.
  pub at: [f64; 4],
  pub kind: PickerKind,
  /// Empty where nothing is chosen.
  pub value: String,
  pub min: Option<String>,
  pub max: Option<String>,
  /// In days, months, weeks or seconds.
  pub step: Option<f64>,
  /// Of the page's `<datalist>`.
  pub suggested: Vec<String>,
  /// It may not be left empty.
  pub required: bool,
}

/// What a page wants and the app decides. Until a window or a dialog is answered the page's scripts stand still.
#[non_exhaustive]
pub enum Request {
  /// Also asked at a redirect, and not for what an `iframe` loads. Answered later, the page is loaded anew, without a
  /// form's fields.
  Navigate { address: String, reply: Reply<()> },
  Window {
    address: String,
    /// In CSS pixels, where the page says it.
    size: Option<(u32, u32)>,
    /// A person's press asked for it, not a script by itself.
    by_person: bool,
    reply: Reply<Opens>,
  },
  Permission {
    site: String,
    what: Permission,
    reply: Reply<()>,
  },
  /// Given the file to write.
  Download {
    address: String,
    suggested: PathBuf,
    size: Option<u64>,
    reply: Reply<PathBuf>,
  },
  /// The menu of the right button. Given the `id` of the command to run; an app may show commands of its own beside
  /// them.
  Menu {
    of: MenuFor,
    items: Vec<MenuItem>,
    reply: Reply<i32>,
  },
  /// The list of a `<select>`. Given the `number` of an option.
  List {
    /// The field, in physical pixels of the page: x, y, width and height.
    at: [f64; 4],
    items: Vec<ListItem>,
    chosen: Option<usize>,
    reply: Reply<usize>,
  },
  /// What a field a person types in may be filled with. Asked again as they type and as the arrows go through them,
  /// each in place of the one before; with no items there is nothing more to offer. Given the number of one. The
  /// focus stays in the page, which reads the keys itself.
  Suggestions {
    at: [f64; 4],
    items: Vec<Suggestion>,
    active: Option<usize>,
    reply: Reply<usize>,
  },
  /// Of a date, a time or a color. Given the value, or an empty one to clear it.
  Picker { of: PickerFor, reply: Reply<String> },
  /// Given what was typed, which only a prompt reads; refused, it is canceled.
  Dialog {
    address: String,
    kind: Dialog,
    text: String,
    suggested: String,
    reply: Reply<String>,
  },
  /// Given what was chosen. The page reads those files.
  Files {
    address: String,
    /// As the page writes them: `.png`, `image/*`.
    accepts: Vec<String>,
    many: bool,
    folder: bool,
    reply: Reply<Vec<PathBuf>>,
  },
  /// The site's own dialog of HTTP. `realm` is what the site says it is for.
  SignIn {
    address: String,
    realm: String,
    reply: Reply<SignIn>,
  },
  /// Allowed, anyone on the way may read and change what the site says. It holds for the site until the browser ends.
  BadCertificate {
    address: String,
    fault: Fault,
    issued_to: String,
    issued_by: String,
    reply: Reply<()>,
  },
  /// An address of another program: `mailto:`, `zoommtg:`. Allowed, the system opens it.
  OutsideApp {
    address: String,
    site: String,
    by_person: bool,
    reply: Reply<()>,
  },
  /// What `Rules` do not know of. It is theirs to remember the answer.
  Question(Question),
}

impl Request {
  /// The page goes where it is sent, its windows open in itself, and an alert is passed over. All else is refused.
  pub fn by_default(self) {
    match self {
      Self::Navigate { reply, .. } => reply.allow(),
      Self::Window { reply, .. } => reply.give(Opens::Here),
      Self::Dialog {
        kind: Dialog::Alert | Dialog::Leave,
        reply,
        ..
      } => reply.give(String::new()),
      _ => {}
    }
  }
}
