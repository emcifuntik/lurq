use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
  /// The machine has no browser to use, or it did not start.
  NoBrowser(String),
  /// The page or the browser ended.
  Gone,
  /// The page's process ended before it answered, and may be there again soon: `Life`.
  Crashed,
  Late,
  /// Waited for on the browser's own thread, where the answer could never come.
  OwnThread,
  Refused(String),
  /// What was asked makes no sense: an address with no site, a cookie with no name.
  Wrong(String),
}

impl fmt::Display for Error {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::NoBrowser(why) => write!(f, "no browser: {why}"),
      Self::Gone => f.write_str("the page is gone"),
      Self::Crashed => f.write_str("the page crashed"),
      Self::Late => f.write_str("the answer did not come in time"),
      Self::OwnThread => f.write_str("waited for on the browser's own thread"),
      Self::Refused(why) => write!(f, "refused: {why}"),
      Self::Wrong(why) => write!(f, "wrong: {why}"),
    }
  }
}

impl std::error::Error for Error {}
