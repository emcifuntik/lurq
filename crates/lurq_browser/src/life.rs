use lurq::app::component::{DevtoolsFormatter, DevtoolsInspectable};
use lurq_browser_engine::{self as engine, Crash};

/// How a page is. The engine's, as a value lurq's DevTools can show.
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

impl From<engine::Life> for Life {
  fn from(life: engine::Life) -> Self {
    match life {
      engine::Life::Asleep => Self::Asleep,
      engine::Life::Stuck => Self::Stuck,
      engine::Life::Crashed(crash) => Self::Crashed(crash),
      engine::Life::Failed(why) => Self::Failed(why),
      _ => Self::Awake,
    }
  }
}

impl DevtoolsInspectable for Life {
  fn inspect(&self, formatter: &mut DevtoolsFormatter<'_>) {
    formatter.value_debug(self);
  }
}
