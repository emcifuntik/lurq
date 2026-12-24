use std::time::Duration;

/// How a page is.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Life {
  Awake,
  /// Its scripts stand still until it is seen or asked something: `Unseen::Asleep`.
  Asleep,
  /// It does not answer what a person does in it: most often a script that never ends. `stop` ends that script.
  Stuck,
  /// It is not brought back by itself any more. `reload` does it, or `go`.
  Crashed(Crash),
  /// The machine has no browser, or it does not start: `reload` tries again.
  Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crash {
  pub of: Part,
  pub why: Cause,
  /// The process's exit code.
  pub code: i32,
}

/// Whose process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
  Page,
  /// Some frame's in it: the page goes on without what was there.
  Frame,
  /// The whole browser's, and every page's with it. A temporary profile begins empty again.
  Browser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cause {
  Crashed,
  /// Ended from outside, as by the task manager.
  Killed,
  NoMemory,
  NotStarted,
  Unknown,
}

/// How often a page that crashed is loaded again by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revive {
  pub times: usize,
  pub within: Duration,
}

impl Revive {
  pub const NEVER: Self = Self {
    times: 0,
    within: Duration::ZERO,
  };
}

/// Twice in a minute.
impl Default for Revive {
  fn default() -> Self {
    Self {
      times: 2,
      within: Duration::from_secs(60),
    }
  }
}

/// What becomes of a page once nobody sees it. One never shown goes on as if it were seen, for an agent to work in,
/// until it may sleep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unseen {
  /// It goes on as if it were seen.
  Awake,
  /// It knows it is hidden, as a tab in the back does: it draws nothing, and its timers are slow.
  #[default]
  Hidden,
  /// Hidden, and asleep once it was asked nothing for so long: no message comes to it. One that loads, plays sound or
  /// owes an answer does not sleep.
  Asleep { after: Duration },
}
