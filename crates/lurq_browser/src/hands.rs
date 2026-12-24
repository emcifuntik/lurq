use std::{
  sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
  },
  time::{Duration, Instant},
};

use lurq::{
  app::component::{DevtoolsFormatter, DevtoolsInspectable},
  core::Signal,
};
use lurq_browser_engine::StaysAwake;

use crate::{WebPage, tell};

/// How long an agent is said to be at work after an act of it: it thinks between two.
const LINGERS: Duration = Duration::from_secs(8);

/// Who works in a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtWork {
  /// No agent does: the page is the person's.
  NoAgent,
  Agent,
  /// The person took the page over: an agent waits until it is given back.
  Person,
  /// The agent asks this of the person, in words of its own, and waits as above.
  Asks(String),
}

impl DevtoolsInspectable for AtWork {
  fn inspect(&self, formatter: &mut DevtoolsFormatter<'_>) {
    formatter.value_debug(self);
  }
}

/// The hands in a page: those of a person, told by the view, and an agent's.
pub(crate) struct Hands {
  pub at_work: Signal<AtWork>,
  /// When a person last pressed or typed in the page, and how often they did.
  last: Mutex<Option<Instant>>,
  touches: AtomicU64,
  /// What was already told to the agent of them.
  told: AtomicU64,
  acts: AtomicU64,
  /// An agent works in pages nobody sees as well.
  awake: Mutex<Option<StaysAwake>>,
}

impl Hands {
  pub fn new() -> Self {
    Self {
      at_work: Signal::new(AtWork::NoAgent),
      last: Mutex::default(),
      touches: AtomicU64::new(0),
      told: AtomicU64::new(0),
      acts: AtomicU64::new(0),
      awake: Mutex::default(),
    }
  }

  pub fn person_is_in(&self) {
    *self.last.lock().unwrap() = Some(Instant::now());
    self.touches.fetch_add(1, Ordering::Relaxed);
  }

  /// Whether the page is the person's now: held, or touched less than `rest` ago.
  pub fn is_persons(&self, rest: Duration) -> bool {
    let holds = |at: &AtWork| matches!(at, AtWork::Person | AtWork::Asks(_));
    self.at_work.with_untracked(holds) || self.last.lock().unwrap().is_some_and(|last| last.elapsed() < rest)
  }

  /// The person may take the page over at the same moment.
  pub fn turn(&self, from: AtWork, to: AtWork) {
    if self.at_work.with_untracked(|at| *at == from) {
      self.at_work.update(|at| {
        if *at == from {
          *at = to;
        }
      });
    }
  }

  /// Whether a person was in the page since this was last asked.
  pub fn was_persons(&self) -> bool {
    let touches = self.touches.load(Ordering::Relaxed);
    self.told.swap(touches, Ordering::Relaxed) != touches
  }
}

impl WebPage {
  /// Who works in the page. Its view shows it, unless told not to (`WebView::shows_agent`).
  pub fn at_work(&self) -> &Signal<AtWork> {
    &self.0.hands.at_work
  }

  /// The person takes the page over: an agent's acts wait until it is given back.
  pub fn take_over(&self) {
    tell(self.at_work(), AtWork::Person);
  }

  /// The page is the agent's to go on in, or what it asked is done.
  pub fn give_back(&self) {
    tell(self.at_work(), AtWork::NoAgent);
  }

  /// It reads, or does something: `acts`. A page the person took over is still theirs.
  pub(crate) fn agent_is_in(&self, acts: bool) {
    let hands = &self.0.hands;
    if acts {
      hands.turn(AtWork::NoAgent, AtWork::Agent);
    }
    hands
      .awake
      .lock()
      .unwrap()
      .get_or_insert_with(|| self.0.page.stay_awake());
    let act = hands.acts.fetch_add(1, Ordering::Relaxed) + 1;
    let page = Arc::downgrade(&self.0);
    self.0.page.after(LINGERS).then(move |_| {
      if let Some(page) = page.upgrade()
        && page.hands.acts.load(Ordering::Relaxed) == act
      {
        page.hands.turn(AtWork::Agent, AtWork::NoAgent);
        let awake = page.hands.awake.lock().unwrap().take();
        drop(awake);
      }
    });
  }
}
