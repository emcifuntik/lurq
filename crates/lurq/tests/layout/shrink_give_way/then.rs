//! A child that gives way in two steps (`shrink_then`): down to one floor in its own order, and on down to a lower
//! floor in a later one, after the orders between are at their floors (issue #344).

use lurq::{
  components::{Rect, Row},
  layout::layout_kind::ShrinkLimit,
};

use super::{LINE_HEIGHT, child_widths, layout_once};

/// A leading button of 300 that gives way to 140 first, then to 48 in order 2; a strip of 400 in order 1, down to
/// 100; and an end of 50 in order 3, down to 20.
fn line() -> Row {
  Row::new()
    .child(
      Rect::new(300.0, LINE_HEIGHT)
        .flex_shrink(1.0)
        .shrink_limit(ShrinkLimit::ContentOr(140.0))
        .shrink_then(2, ShrinkLimit::MinSize)
        .min_width(48.0),
    )
    .child(
      Rect::new(400.0, LINE_HEIGHT)
        .flex_shrink(1.0)
        .shrink_order(1)
        .min_width(100.0),
    )
    .child(
      Rect::new(50.0, LINE_HEIGHT)
        .flex_shrink(1.0)
        .shrink_order(3)
        .min_width(20.0),
    )
}

fn widths_at(short_by: f32) -> Vec<f32> {
  let (_, layout) = layout_once(line(), 750.0 - short_by, LINE_HEIGHT);
  child_widths(&layout)
}

#[test]
fn a_child_gives_way_to_its_first_floor_before_the_later_orders() {
  assert_eq!(widths_at(0.0), [300.0, 400.0, 50.0]);
  assert_eq!(widths_at(100.0), [200.0, 400.0, 50.0], "its first step");
  assert_eq!(widths_at(160.0), [140.0, 400.0, 50.0], "at its first floor");
}

#[test]
fn the_orders_between_give_way_before_its_second_step() {
  assert_eq!(widths_at(260.0), [140.0, 300.0, 50.0], "the strip gives way");
  assert_eq!(widths_at(460.0), [140.0, 100.0, 50.0], "the strip at its floor");
}

#[test]
fn its_second_step_comes_before_the_later_orders() {
  assert_eq!(widths_at(500.0), [100.0, 100.0, 50.0], "on down in order 2");
  assert_eq!(widths_at(552.0), [48.0, 100.0, 50.0], "at its second floor");
  assert_eq!(widths_at(572.0), [48.0, 100.0, 30.0], "then order 3");
}

#[test]
fn a_second_order_not_after_the_first_is_one_step_to_the_lower_floor() {
  let row = Row::new()
    .child(
      Rect::new(300.0, LINE_HEIGHT)
        .flex_shrink(1.0)
        .shrink_order(1)
        .shrink_limit(ShrinkLimit::ContentOr(140.0))
        .shrink_then(0, ShrinkLimit::MinSize)
        .min_width(48.0),
    )
    .child(
      Rect::new(400.0, LINE_HEIGHT)
        .flex_shrink(1.0)
        .shrink_order(2)
        .min_width(100.0),
    );
  let (_, layout) = layout_once(row, 700.0 - 200.0, LINE_HEIGHT);
  assert_eq!(child_widths(&layout), [100.0, 400.0]);
}

/// A group that gives way in two steps down to its content, holding a child that does too (300, to 140, then to 48)
/// and a fixed 50; beside it, 400 in order 1, down to 100.
fn nested() -> Row {
  let group = Row::new()
    .flex_shrink(1.0)
    .shrink_limit(ShrinkLimit::Content)
    .shrink_then(9, ShrinkLimit::Content)
    .child(
      Rect::new(300.0, LINE_HEIGHT)
        .flex_shrink(1.0)
        .shrink_limit(ShrinkLimit::ContentOr(140.0))
        .shrink_then(1, ShrinkLimit::MinSize)
        .min_width(48.0),
    )
    .child(Rect::new(50.0, LINE_HEIGHT));
  Row::new().child(group).child(
    Rect::new(400.0, LINE_HEIGHT)
      .flex_shrink(1.0)
      .shrink_order(1)
      .min_width(100.0),
  )
}

// Issue #351: the first floor of a line that gives way in two steps is its content at its children's first floors,
// and its last their last.
#[test]
fn a_lines_first_floor_is_its_content_before_any_second_step_in_it() {
  let widths_at = |short_by: f32| {
    let (_, layout) = layout_once(nested(), 750.0 - short_by, LINE_HEIGHT);
    let inner = child_widths(&layout.children[0].result);
    (child_widths(&layout), inner[0])
  };
  assert_eq!(widths_at(100.0), (vec![250.0, 400.0], 200.0));
  assert_eq!(widths_at(160.0), (vec![190.0, 400.0], 140.0), "at its first floor");
  assert_eq!(
    widths_at(460.0),
    (vec![190.0, 100.0], 140.0),
    "the later order gives way"
  );
  assert_eq!(widths_at(500.0), (vec![150.0, 100.0], 100.0), "then its second step");
  assert_eq!(widths_at(552.0), (vec![98.0, 100.0], 48.0), "down to its last floor");
}

// Issue #351: the content of a line that can drop a child counts its drop marker, which stands once the child is
// gone, though the line laid out with room for all has dropped it.
#[test]
fn a_lines_content_counts_the_marker_of_what_it_can_drop() {
  use lurq::components::Column;
  // On the other axis between the two lines, as a tab strip holds its list: the outer line does not collapse it.
  let list = Row::new()
    .child(Rect::new(100.0, LINE_HEIGHT))
    .child(
      Rect::new(80.0, LINE_HEIGHT)
        .flex_shrink(1.0)
        .shrink_limit(ShrinkLimit::Drop),
    )
    .child(Row::new().drop_marker(true).child(Rect::new(30.0, LINE_HEIGHT)));
  let row = Row::new()
    .child(
      Column::new()
        .flex_shrink(1.0)
        .shrink_limit(ShrinkLimit::Content)
        .child(list),
    )
    .child(Rect::new(400.0, LINE_HEIGHT).flex_shrink(1.0).shrink_order(1));
  let (_, layout) = layout_once(row, 580.0 - 60.0, LINE_HEIGHT);
  assert_eq!(child_widths(&layout), [130.0, 390.0], "the fixed child and the marker");
  let inner = child_widths(&layout.children[0].result.children[0].result);
  assert_eq!(inner, [100.0, 0.0, 30.0]);
}

// Issue #380: a shrinking child of no size has nothing to give. In order 0 it neither takes the overflow left once
// the others are at their floors nor keeps it from orders 2 and 3.
#[test]
fn a_shrinking_child_of_no_size_does_not_stop_the_later_orders() {
  use lurq::components::Column;
  let row = |empty: Column| {
    Row::new()
      .child(Rect::new(16.0, LINE_HEIGHT))
      .child(
        Rect::new(340.0, LINE_HEIGHT)
          .flex_shrink(1.0)
          .shrink_limit(ShrinkLimit::ContentOr(160.0))
          .shrink_then(2, ShrinkLimit::MinSize)
          .min_width(100.0),
      )
      .child(empty)
      .child(
        Rect::new(160.0, LINE_HEIGHT)
          .flex_shrink(1.0)
          .shrink_limit(ShrinkLimit::ContentOr(134.0))
          .shrink_then(3, ShrinkLimit::MinSize)
          .min_width(40.0),
      )
      .child(Rect::new(31.0, LINE_HEIGHT))
  };
  for (empty, what) in [
    (Column::new().flex_full(1.0, 1.0, Some(0.0)), "grows and shrinks"),
    (Column::new().flex_full(0.0, 1.0, Some(0.0)), "only shrinks"),
    (Column::new().flex_full(1.0, 0.0, Some(0.0)), "only grows"),
  ] {
    let (_, layout) = layout_once(row(empty), 331.0, LINE_HEIGHT);
    assert_eq!(
      child_widths(&layout),
      [16.0, 150.0, 0.0, 134.0, 31.0],
      "an empty column that {what}"
    );
  }
}
