use std::sync::Arc;

use lurq::{
  app::{
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
    events::MouseEvent,
    theme::SpacingSize,
  },
  components::{Column, Row},
  core::{Signal, WebWords, fill},
  files::format_size,
  node::Element,
  ui::{
    Button, ButtonVariant, Dialog, Input, MessageBox, MessageBoxRole, MessageBoxVariant, PasswordInput, current_locale,
  },
};
use lurq_browser_engine::{Dialog as Kind, Fault, Lasts, Permission, Question, Reply, Request, Right, SignIn, Site};

use super::{Asked, Once, Place, file, layer};

/// The characters of a page's own text that are shown: a page may say more than a screen holds.
const LONGEST: usize = 2000;

pub(crate) type Asking = Asked<Wanted>;

/// What waits for a person.
pub(crate) struct Wanted {
  ask: Ask,
  /// Whether a person may be spared the page's next dialogs.
  pub(super) may_be_quiet: bool,
}

enum Ask {
  Dialog {
    address: String,
    kind: Kind,
    text: String,
    suggested: String,
    reply: Once<Reply<String>>,
  },
  SignIn {
    address: String,
    reply: Once<Reply<SignIn>>,
  },
  Certificate {
    address: String,
    fault: Fault,
    issued: String,
    reply: Once<Reply<()>>,
  },
  Right {
    address: String,
    right: Right,
    /// The other app's address, or the file.
    detail: String,
    decides: Once<Decides>,
  },
  Files(file::Files),
}

enum Decides {
  Now(Reply<()>),
  /// They may remember the answer.
  Rules(Question),
}

impl Decides {
  fn decide(self, allowed: bool, remembers: bool) {
    let lasts = if remembers { Lasts::Always } else { Lasts::Once };
    match (self, allowed) {
      (Self::Now(reply), true) => reply.allow(),
      (Self::Now(reply), false) => reply.refuse(),
      (Self::Rules(question), true) => question.allow(lasts),
      (Self::Rules(question), false) => question.refuse(lasts),
    }
  }
}

fn right(address: String, right: Right, detail: String, decides: Decides) -> Ask {
  Ask::Right {
    address,
    right,
    detail,
    decides: Once::new(decides),
  }
}

impl Wanted {
  pub(super) fn of(request: Request) -> Self {
    let ask = match request {
      Request::Dialog {
        address,
        kind,
        text,
        suggested,
        reply,
      } => Ask::Dialog {
        address,
        kind,
        text: match text.char_indices().nth(LONGEST) {
          Some((end, _)) => format!("{}…", &text[..end]),
          None => text,
        },
        suggested,
        reply: Once::new(reply),
      },
      Request::SignIn { address, reply, .. } => Ask::SignIn {
        address,
        reply: Once::new(reply),
      },
      Request::BadCertificate {
        address,
        fault,
        issued_to,
        issued_by,
        reply,
      } => Ask::Certificate {
        address,
        fault,
        issued: format!("{issued_to} ({issued_by})"),
        reply: Once::new(reply),
      },
      Request::Permission { site, what, reply } => {
        right(site, Right::Permission(what), String::new(), Decides::Now(reply))
      }
      Request::OutsideApp {
        address, site, reply, ..
      } => right(site, Right::OutsideApp, address, Decides::Now(reply)),
      Request::Download {
        address,
        suggested,
        size,
        reply,
      } => {
        let name = suggested.file_name().map(|name| name.to_string_lossy().into_owned());
        let size = size.map(format_size);
        let detail = name.into_iter().chain(size).collect::<Vec<_>>().join(", ");
        let reply = Reply::new(move |allowed: Option<()>| {
          if allowed.is_some() {
            reply.give(suggested);
          }
        });
        right(address, Right::Download, detail, Decides::Now(reply))
      }
      Request::Question(question) => right(
        question.address.clone(),
        question.right.clone(),
        String::new(),
        Decides::Rules(question),
      ),
      Request::Files {
        accepts,
        many,
        folder,
        reply,
        ..
      } => Ask::Files(file::Files {
        accepts,
        many,
        folder,
        reply: Once::new(reply),
      }),
      // `Over::show` keeps the others from here.
      _ => right(
        String::new(),
        Right::Navigate,
        String::new(),
        Decides::Now(Reply::new(drop)),
      ),
    };
    Self {
      ask,
      may_be_quiet: false,
    }
  }

  pub(super) fn refuse(&self) {
    match &self.ask {
      Ask::Dialog { reply, .. } => drop(reply.take()),
      Ask::SignIn { reply, .. } => drop(reply.take()),
      Ask::Certificate { reply, .. } => drop(reply.take()),
      Ask::Right { decides, .. } => drop(decides.take()),
      Ask::Files(files) => drop(files.reply.take()),
    }
  }

  /// Of a dialog of the page's scripts, what an agent may answer; of what is the person's alone, that it waits.
  pub(super) fn told(&self) -> Option<serde_json::Value> {
    Some(match &self.ask {
      Ask::Dialog {
        kind, text, suggested, ..
      } => {
        let kind = match kind {
          Kind::Alert => "alert",
          Kind::Confirm => "confirm",
          Kind::Prompt => "prompt",
          Kind::Leave => "leave the page, with what is unsaved in it",
        };
        serde_json::json!({ "dialog": kind, "text": text, "suggested": suggested })
      }
      Ask::SignIn { .. } => serde_json::json!("the person to sign in"),
      Ask::Certificate { .. } => serde_json::json!("the person to say whether the site is to be trusted"),
      Ask::Right { .. } => serde_json::json!("the person to allow the site what it asks for"),
      Ask::Files(_) => serde_json::json!("the person to choose files"),
    })
  }

  /// Whether it is an agent's to answer.
  pub(super) fn answer(&self, accept: bool, text: Option<&str>) -> bool {
    let Ask::Dialog { reply, suggested, .. } = &self.ask else {
      return false;
    };
    if accept {
      reply.give(text.unwrap_or(suggested).to_owned());
    } else {
      drop(reply.take());
    }
    true
  }

  pub(super) fn is_dialog(&self) -> bool {
    matches!(self.ask, Ask::Dialog { .. })
  }
}

pub(crate) struct QuestionHost;

impl Component for QuestionHost {
  type Props = Place;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let place = ctx.props::<Place>().clone();
    let first = place.over().questions.with(|all| all.first().cloned());
    let shown = first.map(|asked| {
      let key = asked.number.to_string();
      let open = Open { place, asked };
      match open.asked.what.ask {
        Ask::Files(_) => ctx.mount_keyed::<file::OpenFiles>(&key, open),
        _ => ctx.mount_keyed::<OpenQuestion>(&key, open),
      }
    });
    layer().with_children(shown)
  }
}

#[derive(Clone)]
pub(super) struct Open {
  place: Place,
  asked: Arc<Asking>,
}

impl PartialEq for Open {
  fn eq(&self, other: &Self) -> bool {
    self.asked.number == other.asked.number && self.place == other.place
  }
}

impl DevtoolsInspectable for Open {}

impl Open {
  pub(super) fn files(&self) -> Option<&file::Files> {
    match &self.asked.what.ask {
      Ask::Files(files) => Some(files),
      _ => None,
    }
  }

  /// The next one is shown. What was not answered is refused.
  pub(super) fn closer(&self) -> impl Fn() + Send + Sync + Clone + 'static + use<> {
    let (over, number) = (self.place.over().clone(), self.asked.number);
    move || over.answered(number)
  }

  /// Answers with what is asked, and shows the next.
  fn answers<Does>(&self, does: Does) -> impl Fn() + Send + Sync + 'static + use<Does>
  where
    Does: Fn(&Ask) + Send + Sync + 'static,
  {
    let (asked, close) = (Arc::clone(&self.asked), self.closer());
    move || {
      does(&asked.what.ask);
      close();
    }
  }
}

struct OpenQuestion {
  open: Signal<bool>,
  /// What a prompt is answered with, or who signs in.
  typed: Signal<String>,
  password: Signal<String>,
  /// The checkbox: the answer lasts, or the page is to ask no more.
  checked: Signal<bool>,
  shows_detail: Signal<bool>,
}

impl Component for OpenQuestion {
  type Props = Open;

  fn create(ctx: &mut Ctx) -> Self {
    let typed = match &ctx.props::<Open>().asked.what.ask {
      Ask::Dialog { suggested, .. } => suggested.clone(),
      _ => String::new(),
    };
    Self {
      open: Signal::new(true),
      typed: Signal::new(typed),
      password: Signal::new(String::new()),
      checked: Signal::new(false),
      shows_detail: Signal::new(false),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let open = ctx.props::<Open>().clone();
    let words = current_locale();
    match &open.asked.what.ask {
      Ask::Dialog {
        address, kind, text, ..
      } => self.dialog(&open, &words.web, address, *kind, text),
      Ask::SignIn { address, .. } => self.sign_in(&open, &words.web, address),
      Ask::Certificate {
        address, fault, issued, ..
      } => self.certificate(&open, &words.web, address, *fault, issued),
      Ask::Right {
        address,
        right,
        detail,
        decides,
      } => {
        let may_last = matches!(&*decides.0.lock().unwrap(), Some(Decides::Rules(_)));
        self.right(&open, &words.web, address, right, detail, may_last)
      }
      Ask::Files(_) => Row::new().into(),
    }
  }
}

fn host(address: &str) -> Option<String> {
  Site::of(address).ok().map(|site| site.host().to_owned())
}

fn of_site(word: &str, address: &str) -> String {
  fill(word, &[("site", host(address).as_deref().unwrap_or(address))])
}

fn wants(words: &WebWords, right: &Right) -> String {
  let word = match right {
    Right::Permission(what) => match what {
      Permission::Microphone => &words.microphone,
      Permission::Camera => &words.camera,
      Permission::Location => &words.location,
      Permission::Notifications => &words.notifications,
      Permission::Sensors => &words.sensors,
      Permission::ReadClipboard => &words.read_clipboard,
      Permission::ManyDownloads => &words.many_downloads,
      Permission::Files => &words.files,
      Permission::Autoplay => &words.autoplay,
      Permission::LocalFonts => &words.local_fonts,
      Permission::Midi => &words.midi,
      Permission::WindowManagement => &words.place_windows,
      _ => &words.something_else,
    },
    Right::Window => &words.open_window,
    Right::Download => &words.download,
    Right::Navigate => &words.go_elsewhere,
    Right::OutsideApp => &words.open_app,
    Right::Agent(tool) => return fill(&words.agent, &[("tool", tool)]),
    _ => &words.something_else,
  };
  word.to_string()
}

impl OpenQuestion {
  fn asks(&self, variant: MessageBoxVariant, title: &str, text: &str) -> MessageBox {
    MessageBox::new(self.open.clone())
      .variant(variant)
      .title(title)
      .description(text)
  }

  fn dialog(&self, open: &Open, words: &WebWords, address: &str, kind: Kind, text: &str) -> Element {
    let title = match host(address) {
      Some(site) => fill(&words.says, &[("site", &site)]),
      None => words.page_says.to_string(),
    };
    let cancel = current_locale().common.cancel.clone();
    let quiet = {
      let (over, checked) = (open.place.over().clone(), self.checked.clone());
      move || {
        if checked.get_untracked() {
          over.be_quiet();
        }
      }
    };
    let typed = self.typed.clone();
    let hushes = quiet.clone();
    let give = Arc::new(open.answers(move |ask| {
      hushes();
      if let Ask::Dialog { reply, .. } = ask {
        reply.give(typed.get_untracked());
      }
    }));
    let refuse = Arc::new(open.answers(move |_| quiet()));
    let may_be_quiet = open.asked.what.may_be_quiet;
    let checkable = |asks: MessageBox| match may_be_quiet {
      true => asks.checkbox(&words.no_more, self.checked.clone()),
      false => asks,
    };
    let (yes, no) = (Arc::clone(&give), Arc::clone(&refuse));
    match kind {
      Kind::Alert => checkable(self.asks(MessageBoxVariant::Info, &title, text))
        .answer(&words.ok, MessageBoxRole::Default, move || yes())
        .into(),
      Kind::Confirm => checkable(self.asks(MessageBoxVariant::Question, &title, text))
        .answer(&cancel, MessageBoxRole::Cancel, move || no())
        .answer(&words.ok, MessageBoxRole::Default, move || yes())
        .into(),
      Kind::Leave => self
        .asks(MessageBoxVariant::Warning, &words.leave_title, &words.leave_text)
        .answer(&words.stay, MessageBoxRole::Cancel, move || no())
        .answer(&words.leave, MessageBoxRole::Destructive, move || yes())
        .into(),
      Kind::Prompt => {
        let field = Input::new(self.typed.clone()).label(text).full_width(true);
        self.form(&title, text, field, &words.ok, give, refuse)
      }
    }
  }

  /// A dialog with something to type in it. Enter gives it, as the button does.
  fn form(
    &self,
    title: &str,
    text: &str,
    fields: impl Into<Element>,
    yes: &str,
    give: Arc<dyn Fn() + Send + Sync>,
    refuse: Arc<dyn Fn() + Send + Sync>,
  ) -> Element {
    let (cancel, enter) = (Arc::clone(&refuse), Arc::clone(&give));
    let mut dialog = Dialog::new(self.open.clone())
      .title(title)
      .close_button(false)
      .dismiss_on_veil(false)
      .on_dismiss(move || refuse())
      .on_confirm(move || enter())
      .child(fields)
      .footer(
        Button::new(&current_locale().common.cancel)
          .variant(ButtonVariant::Outline)
          .on_click(move |_: MouseEvent| cancel()),
      )
      .footer(Button::new(yes).on_click(move |_: MouseEvent| give()));
    if !text.is_empty() {
      dialog = dialog.description(text);
    }
    dialog.into()
  }

  fn sign_in(&self, open: &Open, words: &WebWords, address: &str) -> Element {
    let (user, password) = (self.typed.clone(), self.password.clone());
    let give = Arc::new(open.answers(move |ask| {
      if let Ask::SignIn { reply, .. } = ask {
        reply.give(SignIn {
          user: user.get_untracked(),
          password: password.get_untracked(),
        });
      }
    }));
    let fields = Column::new()
      .spacing(SpacingSize::Sm)
      .child(
        Input::new(self.typed.clone())
          .label(&words.user)
          .placeholder(&words.user)
          .full_width(true),
      )
      .child(
        PasswordInput::new(self.password.clone())
          .label(&words.password)
          .placeholder(&words.password)
          .full_width(true),
      );
    let refuse = Arc::new(open.answers(|_| {}));
    let title = of_site(&words.sign_in_to, address);
    self.form(&title, "", fields, &words.sign_in, give, refuse)
  }

  fn certificate(&self, open: &Open, words: &WebWords, address: &str, fault: Fault, issued: &str) -> Element {
    let why = match fault {
      Fault::Expired => &words.expired,
      Fault::WrongName => &words.wrong_name,
      Fault::Untrusted => &words.untrusted,
      Fault::Revoked => &words.revoked,
      _ => &words.bad_certificate,
    };
    let text = format!("{why} {}", words.risk);
    let refuse = open.answers(|_| {});
    let go_on = open.answers(|ask| {
      if let Ask::Certificate { reply, .. } = ask {
        reply.give(());
      }
    });
    self
      .asks(MessageBoxVariant::Warning, &of_site(&words.not_private, address), &text)
      .detail(issued, self.shows_detail.clone())
      .answer(&current_locale().common.back, MessageBoxRole::Cancel, refuse)
      .answer(&words.go_on, MessageBoxRole::Destructive, go_on)
      .into()
  }

  fn right(
    &self,
    open: &Open,
    words: &WebWords,
    address: &str,
    right: &Right,
    detail: &str,
    may_last: bool,
  ) -> Element {
    let decide = |allowed: bool| {
      let checked = self.checked.clone();
      open.answers(move |ask| {
        if let Ask::Right { decides, .. } = ask
          && let Some(decides) = decides.take()
        {
          decides.decide(allowed, checked.get_untracked());
        }
      })
    };
    let wants = wants(words, right);
    let text = match detail {
      "" => wants,
      detail => format!("{wants}: {detail}"),
    };
    let mut asks = self.asks(MessageBoxVariant::Question, &of_site(&words.asks, address), &text);
    if may_last {
      asks = asks.checkbox(&words.remember, self.checked.clone());
    }
    asks
      .answer(&words.block, MessageBoxRole::Cancel, decide(false))
      .answer(&words.allow, MessageBoxRole::Default, decide(true))
      .into()
  }
}
