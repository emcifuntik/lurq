use crate::core::Signal;

/// Which way a line runs: where its start is. Left to right, a line starts at the left; right to left (Arabic,
/// Hebrew), at the right.
///
/// It is the app's ([`App::set_direction`](crate::app::App::set_direction)), and a subtree's where an element says
/// its own (`.direction(..)` on the element, [`Ctx::in_direction`](crate::app::ctx::Ctx::in_direction) around what
/// builds it). What is written by a side (`padding_left`, `.offset(x, y)`, `.absolute(x, ..)`) is where it is
/// written in either direction; what is named by its start or its end follows the direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
  /// Left to right: the start is the left.
  #[default]
  Ltr,
  /// Right to left: the start is the right.
  Rtl,
}

impl Direction {
  /// Whether the start is the right.
  pub fn is_rtl(self) -> bool {
    self == Self::Rtl
  }
}

#[cfg(feature = "devtools")]
impl crate::app::component::DevtoolsInspectable for Direction {
  fn inspect(&self, formatter: &mut crate::app::component::DevtoolsFormatter<'_>) {
    formatter.value_debug(self);
  }
}

/// The app's direction, which [`App::set_direction`](crate::app::App::set_direction) sets: read so that what reads
/// it in a render is rendered again when it changes.
#[derive(Clone)]
pub(crate) struct AppDirection {
  current: Signal<Direction>,
}

impl AppDirection {
  pub fn new() -> Self {
    Self {
      current: Signal::new(Direction::Ltr),
    }
  }

  /// The direction, read so that the render reading it is run again when it changes.
  pub fn get(&self) -> Direction {
    self.current.get()
  }

  /// The direction, read by what is not a render: a layout pass.
  pub fn get_untracked(&self) -> Direction {
    self.current.get_untracked()
  }

  /// Sets it: nothing is told where it is the one it was.
  pub fn set(&self, direction: Direction) {
    if self.current.get_untracked() != direction {
      self.current.set(direction);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn left_to_right_is_what_nothing_set() {
    assert_eq!(Direction::default(), Direction::Ltr);
    assert!(!Direction::Ltr.is_rtl());
    assert!(Direction::Rtl.is_rtl());
    assert_eq!(AppDirection::new().get_untracked(), Direction::Ltr);
  }

  #[test]
  fn what_reads_the_apps_direction_reads_what_was_last_set() {
    let held = AppDirection::new();
    let other = held.clone();
    held.set(Direction::Rtl);
    assert_eq!(other.get_untracked(), Direction::Rtl);
    held.set(Direction::Ltr);
    assert_eq!(other.get_untracked(), Direction::Ltr);
  }
}
