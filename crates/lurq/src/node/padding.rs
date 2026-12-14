use crate::node::{dimension::Dimension, spacing_value::SpacingValue};

/// The room between an element's box and what is in it, by side.
///
/// `left` and `right` are those sides in either direction. `start` and `end` are the sides a line starts and ends
/// at ([`Direction`](crate::layout::Direction)): the left and the right left to right, the right and the left right
/// to left. One of them that is given stands in place of the side it is, so `Padding::horizontal(8.0).start(16.0)`
/// is 16 where the line starts and 8 where it ends.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Padding {
  pub left: SpacingValue,
  pub top: SpacingValue,
  pub right: SpacingValue,
  pub bottom: SpacingValue,
  /// The side a line starts at, in place of `left` or `right` there: none while it is the default.
  pub start: SpacingValue,
  /// The side a line ends at, in place of `right` or `left` there: none while it is the default.
  pub end: SpacingValue,
}

impl Padding {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn all(value: impl Into<SpacingValue>) -> Self {
    let value = value.into();
    Self {
      left: value,
      top: value,
      right: value,
      bottom: value,
      ..Self::default()
    }
  }

  pub fn symmetric(horizontal: impl Into<SpacingValue>, vertical: impl Into<SpacingValue>) -> Self {
    let horizontal = horizontal.into();
    let vertical = vertical.into();
    Self {
      left: horizontal,
      right: horizontal,
      top: vertical,
      bottom: vertical,
      ..Self::default()
    }
  }

  pub fn horizontal(value: impl Into<SpacingValue>) -> Self {
    let value = value.into();
    Self {
      left: value,
      right: value,
      ..Self::default()
    }
  }

  pub fn vertical(value: impl Into<SpacingValue>) -> Self {
    let value = value.into();
    Self {
      top: value,
      bottom: value,
      ..Self::default()
    }
  }

  pub fn left(mut self, value: impl Into<SpacingValue>) -> Self {
    self.left = value.into();
    self
  }

  pub fn top(mut self, value: impl Into<SpacingValue>) -> Self {
    self.top = value.into();
    self
  }

  pub fn right(mut self, value: impl Into<SpacingValue>) -> Self {
    self.right = value.into();
    self
  }

  pub fn bottom(mut self, value: impl Into<SpacingValue>) -> Self {
    self.bottom = value.into();
    self
  }

  /// The side a line starts at: the left, or the right in a right-to-left direction.
  pub fn start(mut self, value: impl Into<SpacingValue>) -> Self {
    self.start = value.into();
    self
  }

  /// The side a line ends at: the right, or the left in a right-to-left direction.
  pub fn end(mut self, value: impl Into<SpacingValue>) -> Self {
    self.end = value.into();
    self
  }

  /// The padding by its four sides in `direction`: `start` and `end`, where they are given, in place of the
  /// sides they are there, and none of their own left.
  pub fn in_direction(&self, direction: crate::layout::Direction) -> Self {
    let given = |by_line: SpacingValue, by_side: SpacingValue| {
      if by_line != SpacingValue::default() {
        by_line
      } else {
        by_side
      }
    };
    let (at_left, at_right) = if direction.is_rtl() {
      (self.end, self.start)
    } else {
      (self.start, self.end)
    };
    Self {
      left: given(at_left, self.left),
      top: self.top,
      right: given(at_right, self.right),
      bottom: self.bottom,
      start: SpacingValue::default(),
      end: SpacingValue::default(),
    }
  }

  /// Takes every side `other` gives. A side it gives by its name takes the place of what this one had there by
  /// start or end as left to right reads them (`left` of `start`, `right` of `end`): `.padding_left(..)` after a
  /// `padding_start(..)` is the padding of that side, as it was before a padding had a start. One it gives by
  /// start or end is kept beside the sides by name, and stands in their place where it is.
  pub fn merge_from(&mut self, other: &Padding) {
    if other.left != SpacingValue::default() {
      self.left = other.left;
      self.start = SpacingValue::default();
    }
    if other.top != SpacingValue::default() {
      self.top = other.top;
    }
    if other.right != SpacingValue::default() {
      self.right = other.right;
      self.end = SpacingValue::default();
    }
    if other.bottom != SpacingValue::default() {
      self.bottom = other.bottom;
    }
    if other.start != SpacingValue::default() {
      self.start = other.start;
    }
    if other.end != SpacingValue::default() {
      self.end = other.end;
    }
  }

  pub fn get_left(&self) -> &SpacingValue {
    &self.left
  }

  pub fn get_top(&self) -> &SpacingValue {
    &self.top
  }

  pub fn get_right(&self) -> &SpacingValue {
    &self.right
  }

  pub fn get_bottom(&self) -> &SpacingValue {
    &self.bottom
  }
}

impl From<f32> for Padding {
  fn from(value: f32) -> Self {
    Self::all(value)
  }
}

impl From<Dimension> for Padding {
  fn from(value: Dimension) -> Self {
    Self::all(value)
  }
}

impl From<SpacingValue> for Padding {
  fn from(value: SpacingValue) -> Self {
    Self::all(value)
  }
}

impl From<crate::app::theme::SpacingSize> for Padding {
  fn from(value: crate::app::theme::SpacingSize) -> Self {
    Self::all(value)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::layout::Direction;

  fn px(value: f32) -> SpacingValue {
    SpacingValue::from(value)
  }

  #[test]
  fn a_side_by_start_or_end_is_the_side_the_line_starts_or_ends_at() {
    let padding = Padding::new().start(8.0).end(2.0).top(1.0);
    let ltr = padding.in_direction(Direction::Ltr);
    assert_eq!((ltr.left, ltr.right, ltr.top), (px(8.0), px(2.0), px(1.0)));
    let rtl = padding.in_direction(Direction::Rtl);
    assert_eq!((rtl.left, rtl.right, rtl.top), (px(2.0), px(8.0), px(1.0)));
    // By its sides it names nothing by start and end any more: asked again, in any direction, it is the same.
    assert_eq!((rtl.start, rtl.end), (SpacingValue::default(), SpacingValue::default()));
    assert_eq!(rtl.in_direction(Direction::Ltr), rtl);
  }

  #[test]
  fn a_side_by_start_or_end_stands_in_place_of_the_side_it_is() {
    // 4 on both sides, and 16 where the line starts.
    let padding = Padding::horizontal(4.0).start(16.0);
    let ltr = padding.in_direction(Direction::Ltr);
    assert_eq!((ltr.left, ltr.right), (px(16.0), px(4.0)));
    let rtl = padding.in_direction(Direction::Rtl);
    assert_eq!((rtl.left, rtl.right), (px(4.0), px(16.0)));
    // A side by its name is where it is named in either direction.
    let sided = Padding::new().left(3.0).right(5.0);
    assert_eq!(sided.in_direction(Direction::Rtl), sided);
  }

  #[test]
  fn merging_takes_what_the_other_gives_by_start_and_end_too() {
    let mut padding = Padding::all(4.0);
    padding.merge_from(&Padding::new().end(9.0));
    assert_eq!(padding.end, px(9.0));
    assert_eq!(padding.left, px(4.0));
    assert_eq!(padding.start, SpacingValue::default());
  }

  #[test]
  fn a_side_given_by_its_name_after_one_by_start_takes_its_place() {
    // What a component did before a padding had a start: its part's padding, then the room of an icon over it.
    let mut padding = Padding::new().start(10.0).end(8.0);
    padding.merge_from(&Padding::new().left(26.0));
    let ltr = padding.in_direction(Direction::Ltr);
    assert_eq!(
      (ltr.left, ltr.right),
      (px(26.0), px(8.0)),
      "left to right it is the padding it was"
    );
    // And the other way round the start is the one given last.
    let mut padding = Padding::new().left(26.0);
    padding.merge_from(&Padding::new().start(10.0));
    assert_eq!(padding.in_direction(Direction::Ltr).left, px(10.0));
    // One value that gives both is its start where the line starts.
    let mut padding = Padding::new().start(3.0);
    padding.merge_from(&Padding::horizontal(8.0).start(16.0));
    let rtl = padding.in_direction(Direction::Rtl);
    assert_eq!((rtl.left, rtl.right), (px(8.0), px(16.0)));
  }
}
