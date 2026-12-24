//! What a page opens, and what became of it, drawn over it with lurq's components.

mod file;
mod list;
mod menu;
mod picker;
mod question;
mod rest;
mod work;

use std::sync::{
  Arc, Mutex,
  atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
};

use lurq::{
  app::{
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
    events::MouseEvent,
  },
  components::Row,
  core::{ElementRef, Signal},
  node::{Element, HitTestBehavior, dimension::Dimension},
};
use lurq_browser_engine::{ListItem, MenuFor, MenuItem, PickerFor, Reply, Request, Suggestion};

use crate::WebPage;

/// A page's dialogs may not hold the app: from the second on a person may be spared the rest.
const PATIENCE: u64 = 1;

/// What is answered with by whichever handler is first. A reply let go of refuses, and what was drawn may be held by
/// its handlers for a while after, so it is taken out as it closes.
pub(crate) struct Once<T>(Mutex<Option<T>>);

impl<T> Once<T> {
  fn new(answers: T) -> Self {
    Self(Mutex::new(Some(answers)))
  }

  fn take(&self) -> Option<T> {
    self.0.lock().unwrap().take()
  }
}

impl<T> Once<Reply<T>> {
  fn give(&self, answer: T) {
    if let Some(reply) = self.take() {
      reply.give(answer);
    }
  }
}

pub(crate) enum What {
  Menu {
    of: MenuFor,
    items: Vec<MenuItem>,
    reply: Once<Reply<i32>>,
  },
  List {
    at: [f64; 4],
    items: Vec<ListItem>,
    chosen: Option<usize>,
    reply: Once<Reply<usize>>,
  },
  Suggestions {
    at: [f64; 4],
    items: Vec<Suggestion>,
    active: Option<usize>,
    reply: Once<Reply<usize>>,
  },
  Picker {
    of: PickerFor,
    reply: Once<Reply<String>>,
  },
}

impl What {
  fn refuse(&self) {
    match self {
      Self::Menu { reply, .. } => drop(reply.take()),
      Self::List { reply, .. } | Self::Suggestions { reply, .. } => drop(reply.take()),
      Self::Picker { reply, .. } => drop(reply.take()),
    }
  }
}

pub(crate) struct Asked<T> {
  number: u64,
  what: T,
}

impl<T> DevtoolsInspectable for Asked<T> {}

/// Its clones are the same.
#[derive(Clone)]
pub(crate) struct Over {
  /// One at a time, beside what was pressed.
  beside: Signal<Option<Arc<Asked<What>>>>,
  /// One after another, over the whole of the page. The first is the one seen.
  questions: Signal<Vec<Arc<question::Asking>>>,
  /// The dialogs of the page's scripts since it was loaded, and whether there are to be no more.
  dialogs: Arc<AtomicU64>,
  is_quiet: Arc<AtomicBool>,
  /// The desks whose agents may answer those dialogs.
  desks: Arc<AtomicUsize>,
}

fn is_suggesting(shown: &Option<Arc<Asked<What>>>) -> bool {
  let what = shown.as_ref().map(|shown| &shown.what);
  matches!(what, Some(What::Suggestions { .. }))
}

fn next() -> u64 {
  static NEXT: AtomicU64 = AtomicU64::new(0);
  NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Over {
  pub fn new() -> Self {
    Self {
      beside: Signal::new(None),
      questions: Signal::new(Vec::new()),
      dialogs: Arc::default(),
      is_quiet: Arc::default(),
      desks: Arc::default(),
    }
  }

  /// Whether an agent answers it, where no person can.
  pub fn is_agents(&self, request: &Request) -> bool {
    matches!(request, Request::Dialog { .. }) && self.desks.load(Ordering::Relaxed) > 0
  }

  pub fn is_at_a_desk(&self) {
    self.desks.fetch_add(1, Ordering::Relaxed);
  }

  /// `is_seen` is whether a person can answer what the agent did not.
  pub fn leaves_a_desk(&self, is_seen: bool) {
    if self.desks.fetch_sub(1, Ordering::Relaxed) == 1 && !is_seen {
      while self.answer_dialog(false, None) {}
    }
  }

  /// Gives back what is not to be drawn.
  pub fn show(&self, request: Request) -> Option<Request> {
    if !Self::draws(&request) {
      return Some(request);
    }
    let what = match request {
      Request::Menu { of, items, reply } if !items.is_empty() => What::Menu {
        of,
        items,
        reply: Once::new(reply),
      },
      Request::List {
        at,
        items,
        chosen,
        reply,
      } if !items.is_empty() => What::List {
        at,
        items,
        chosen,
        reply: Once::new(reply),
      },
      Request::Suggestions { items, .. } if items.is_empty() => {
        if self.beside.with_untracked(is_suggesting) {
          self.open(None);
        }
        return None;
      }
      Request::Suggestions {
        at,
        items,
        active,
        reply,
      } => What::Suggestions {
        at,
        items,
        active,
        reply: Once::new(reply),
      },
      Request::Picker { of, reply } => What::Picker {
        of,
        reply: Once::new(reply),
      },
      Request::Dialog { .. } if self.is_quiet.load(Ordering::Relaxed) => return Some(request),
      other => {
        let mut wanted = question::Wanted::of(other);
        if wanted.is_dialog() {
          wanted.may_be_quiet = self.dialogs.fetch_add(1, Ordering::Relaxed) >= PATIENCE;
        }
        let asked = Arc::new(Asked {
          number: next(),
          what: wanted,
        });
        self.questions.update(|all| all.push(asked));
        return None;
      }
    };
    self.open(Some(Arc::new(Asked { number: next(), what })));
    None
  }

  /// Where a page goes is not a person's to be asked, but by an app's own rules.
  fn draws(request: &Request) -> bool {
    !matches!(request, Request::Navigate { .. } | Request::Window { .. })
  }

  fn open(&self, next: Option<Arc<Asked<What>>>) {
    let before = self.beside.get_untracked();
    if before.is_none() && next.is_none() {
      return;
    }
    self.beside.set(next);
    if let Some(before) = before {
      before.what.refuse();
    }
  }

  fn close(&self, number: u64) {
    let shown = self.beside.get_untracked().filter(|shown| shown.number == number);
    match shown.map(|shown| matches!(shown.what, What::Menu { .. })) {
      // A menu is closed first and says what was chosen after, so it refuses only as it is let go of.
      Some(true) => self.beside.set(None),
      Some(false) => self.open(None),
      None => {}
    }
  }

  fn answered(&self, number: u64) {
    self.leave_only(|asked| asked.number != number);
  }

  fn leave_only(&self, stays: impl Fn(&question::Asking) -> bool) {
    let (stay, go): (Vec<_>, Vec<_>) = self
      .questions
      .get_untracked()
      .into_iter()
      .partition(|asked| stays(asked));
    if !go.is_empty() {
      self.questions.set(stay);
      go.iter().for_each(|asked| asked.what.refuse());
    }
  }

  /// The dialog of the page's scripts that is seen, as an agent is told of it.
  pub fn dialog(&self) -> Option<serde_json::Value> {
    self.questions.with_untracked(|all| all.first()?.what.told())
  }

  /// Whether there was one to answer.
  pub fn answer_dialog(&self, accept: bool, text: Option<&str>) -> bool {
    let first = self.questions.with_untracked(|all| all.first().cloned());
    let is_answered = first.as_ref().is_some_and(|asked| asked.what.answer(accept, text));
    if let Some(asked) = first.filter(|_| is_answered) {
      self.answered(asked.number);
    }
    is_answered
  }

  pub fn be_quiet(&self) {
    self.is_quiet.store(true, Ordering::Relaxed);
  }

  /// Refuses all that is open: the page is another.
  pub fn clear(&self) {
    self.open(None);
    self.leave_only(|_| false);
  }

  /// No view shows it any more: only an agent can still answer.
  pub fn is_unseen(&self) {
    let has_agent = self.desks.load(Ordering::Relaxed) > 0;
    self.open(None);
    self.leave_only(|asked| has_agent && asked.what.is_dialog());
  }

  /// Another page is loaded in its place.
  pub fn begin(&self) {
    self.clear();
    self.dialogs.store(0, Ordering::Relaxed);
    self.is_quiet.store(false, Ordering::Relaxed);
  }
}

/// What each part of it is mounted with. The anchor is the page's box, one for as long as the view lives.
#[derive(Clone)]
pub(crate) struct Place {
  pub page: WebPage,
  pub anchor: ElementRef,
}

impl PartialEq for Place {
  fn eq(&self, other: &Self) -> bool {
    self.page == other.page
  }
}

impl DevtoolsInspectable for Place {}

impl Place {
  fn over(&self) -> &Over {
    &self.page.0.over
  }
}

/// As large as the page, and pressed only where something is in it.
fn layer() -> Row {
  let full = Dimension::Pct(100.0);
  Row::new()
    .absolute(0.0, 0.0, full, full)
    .hit_test(HitTestBehavior::ContentOnly)
}

/// Beside the page and not in it: what is pressed here would go on to the page.
pub(crate) fn mount(ctx: &mut Ctx, page: &WebPage, anchor: &ElementRef, shows_agent: bool) -> Vec<Element> {
  let place = Place {
    page: page.clone(),
    anchor: anchor.clone(),
  };
  let work = shows_agent.then(|| ctx.mount_keyed::<work::WorkHost>("work", place.clone()));
  let over = [
    ctx.mount::<rest::RestHost>(place.clone()),
    ctx.mount::<BesideHost>(place.clone()),
    ctx.mount::<question::QuestionHost>(place),
  ];
  work.into_iter().chain(over).collect()
}

pub(crate) struct BesideHost;

impl Component for BesideHost {
  type Props = Place;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let place = ctx.props::<Place>().clone();
    let asked = place.over().beside.get();
    let shown = asked.map(|asked| {
      let (key, open) = (asked.number.to_string(), Open { place, asked });
      match open.asked.what {
        What::Menu { .. } => ctx.mount_keyed::<menu::OpenMenu>(&key, open),
        What::List { .. } => ctx.mount_keyed::<list::OpenList>(&key, open),
        // One list for as long as they are offered: each letter typed is another request.
        What::Suggestions { .. } => ctx.mount_keyed::<list::OpenSuggestions>("suggestions", open),
        What::Picker { .. } => ctx.mount_keyed::<picker::OpenPicker>(&key, open),
      }
    });
    layer().with_children(shown)
  }
}

#[derive(Clone)]
pub(crate) struct Open {
  place: Place,
  asked: Arc<Asked<What>>,
}

impl PartialEq for Open {
  fn eq(&self, other: &Self) -> bool {
    self.asked.number == other.asked.number && self.place == other.place
  }
}

impl DevtoolsInspectable for Open {}

impl Open {
  /// Closes it. What was not answered is refused with it.
  fn closer(&self) -> impl Fn() + Send + Sync + Clone + 'static + use<> {
    let (over, number) = (self.place.over().clone(), self.asked.number);
    move || over.close(number)
  }

  /// Stands where the page's field is, for what opens beside it.
  fn field(&self, [x, y, width, height]: [f64; 4], at: &ElementRef) -> Row {
    let scale = self.place.page.scale();
    let side = |length: f64| (length / scale) as f32;
    Row::new()
      .absolute(
        side(x),
        side(y),
        Dimension::Px(side(width)),
        Dimension::Px(side(height)),
      )
      .hit_test(HitTestBehavior::None)
      .ref_element(at.clone())
  }

  /// The same, where a press on the field closes what it opened: the page would open it again.
  fn closing_field(&self, at: [f64; 4], of: &ElementRef, close: impl Fn() + Send + Sync + 'static) -> Row {
    let close = move |event: MouseEvent| {
      event.prevent_default();
      close();
    };
    self.field(at, of).hit_test(HitTestBehavior::Auto).on_mouse_down(close)
  }
}
