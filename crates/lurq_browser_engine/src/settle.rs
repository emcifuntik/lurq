use std::time::Duration;

/// When a page counts as settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settle {
  /// Nothing happened in it for so long.
  pub quiet: Duration,
  pub limit: Duration,
}

impl Default for Settle {
  fn default() -> Self {
    Self {
      quiet: Duration::from_millis(300),
      limit: Duration::from_secs(10),
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
  /// Nothing loads and nothing changes.
  Quiet,
  /// The limit came first.
  Busy,
  /// Its scripts stand still until a dialog or a sign-in is answered.
  Waits,
}
