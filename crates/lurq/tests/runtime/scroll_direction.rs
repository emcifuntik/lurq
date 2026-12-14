//! A scroll container that is laid out right to left: its content starts at its right edge, `scroll_x` is how
//! far it is from there, and the bar down is at the left. What a device moves it by (a wheel, an arrow) is by
//! the sides it has in either direction.

use lurq::{
  app::{Tree, events::ScrollPhase},
  components::{Rect, Row, ScrollBoth, ScrollHorizontal},
  layout::{
    Direction,
    layout_kind::{ScrollAxis, ScrollState},
    scrollbar::{ScrollBarPlacement, ScrollBarStyle, ScrollBarVisibility},
  },
  node::color::Color,
};

use crate::support::run_pass;

const FIRST: Color = Color::new(255, 0, 0, 255);
const LAST: Color = Color::new(0, 0, 255, 255);

/// A strip 100 wide over a row of four boxes of 100: the first one red, the last one blue.
fn strip(state: &ScrollState, direction: Direction, boxes: usize) -> ScrollHorizontal {
  let row = (0..boxes).fold(Row::new().spacing(0.0), |row, index| {
    let color = match index {
      0 => FIRST,
      index if index == boxes - 1 => LAST,
      _ => Color::new(0, 255, 0, 255),
    };
    row.child(Rect::new(100.0, 50.0).background(color))
  });
  ScrollHorizontal::new(row)
    .with_scroll_state(state.clone())
    .size(100.0, 50.0)
    .direction(direction)
}

/// The left edge of the box filled with `color`, in the window.
fn left_of(tree: &mut Tree, color: Color) -> f32 {
  tree
    .find_element(|element| element.color() == Some(color))
    .expect("the box is in the tree")
    .bounds()
    .x
}

fn laid_out(direction: Direction) -> (Tree, ScrollState) {
  let state = ScrollState::new();
  let mut tree = Tree::new();
  tree.set_root(strip(&state, direction, 4));
  run_pass(&mut tree);
  (tree, state)
}

#[test]
fn right_to_left_the_content_starts_at_its_right_edge() {
  let (mut tree, state) = laid_out(Direction::Rtl);
  assert!(state.starts_at_right());
  assert_eq!(state.scroll_x(), 0.0, "it is at its start");
  assert_eq!(
    state.scroll_left(),
    300.0,
    "which is as far from its left edge as it scrolls"
  );
  assert_eq!(left_of(&mut tree, FIRST), 0.0, "the first box is the one that shows");
  assert_eq!(
    left_of(&mut tree, LAST),
    -300.0,
    "and the last is three boxes to its left"
  );

  // Left to right nothing is another way than it was.
  let (mut tree, state) = laid_out(Direction::Ltr);
  assert!(!state.starts_at_right());
  assert_eq!((state.scroll_x(), state.scroll_left()), (0.0, 0.0));
  assert_eq!(left_of(&mut tree, FIRST), 0.0);
  assert_eq!(left_of(&mut tree, LAST), 300.0);
}

#[test]
fn an_offset_is_from_the_start_and_a_move_toward_the_end() {
  let (mut tree, state) = laid_out(Direction::Rtl);
  state.set_scroll(100.0, 0.0);
  run_pass(&mut tree);
  assert_eq!((state.scroll_x(), state.scroll_left()), (100.0, 200.0));
  assert_eq!(
    left_of(&mut tree, FIRST),
    100.0,
    "the first box went a box out at the right"
  );

  state.scroll_by(50.0, 0.0);
  run_pass(&mut tree);
  assert_eq!(state.scroll_x(), 150.0, "a move goes on toward the end");

  assert_eq!(
    state.scroll_by_with_overflow(400.0, 0.0),
    (250.0, 0.0),
    "as far as the content goes"
  );
  run_pass(&mut tree);
  assert_eq!((state.scroll_x(), state.scroll_left()), (300.0, 0.0));
  assert_eq!(left_of(&mut tree, LAST), 0.0, "at its end the last box shows");

  state.set_scroll_left(300.0, 0.0);
  run_pass(&mut tree);
  assert_eq!(state.scroll_x(), 0.0, "by its left edge, the most is the start");
}

#[test]
fn the_edges_asked_for_by_name_are_the_ones_named() {
  let (mut tree, state) = laid_out(Direction::Rtl);
  state.scroll_to_end_pending();
  run_pass(&mut tree);
  assert_eq!((state.scroll_x(), state.scroll_left()), (300.0, 0.0));
  state.scroll_to_start_pending();
  run_pass(&mut tree);
  assert_eq!((state.scroll_x(), state.scroll_left()), (0.0, 300.0));
  // A side is a side: the left edge is where the content ends.
  state.scroll_to_left_pending();
  run_pass(&mut tree);
  assert_eq!(state.scroll_left(), 0.0);
  state.scroll_to_right_pending();
  run_pass(&mut tree);
  assert_eq!(state.scroll_left(), 300.0);

  // An offset asked for before a layout is from the start as well.
  state.set_scroll_pending(200.0, 0.0);
  run_pass(&mut tree);
  assert_eq!((state.scroll_x(), state.scroll_left()), (200.0, 100.0));
}

#[test]
fn content_that_grows_stays_as_far_from_its_start_as_it_was() {
  let state = ScrollState::new();
  let mut tree = Tree::new();
  tree.set_root(strip(&state, Direction::Rtl, 4));
  run_pass(&mut tree);
  state.set_scroll(100.0, 0.0);
  run_pass(&mut tree);

  // Two more boxes at the end: what showed still shows.
  tree.set_root(strip(&state, Direction::Rtl, 6));
  run_pass(&mut tree);
  assert_eq!(state.scroll_x(), 100.0);
  assert_eq!(state.scroll_left(), 400.0);
  assert_eq!(left_of(&mut tree, FIRST), 100.0, "the first box is where it was");
}

#[test]
fn a_wheel_and_an_arrow_move_the_content_by_its_sides() {
  let (mut tree, state) = laid_out(Direction::Rtl);
  // The wheel that moves a left-to-right strip on from its start has nowhere to take this one, which is at
  // its right edge already.
  tree.scroll(10.0, 10.0, -60.0, 0.0, ScrollPhase::Scroll);
  run_pass(&mut tree);
  assert_eq!(state.scroll_left(), 300.0);
  // Turned the other way it shows what is to the left: the content's end.
  tree.scroll(10.0, 10.0, 60.0, 0.0, ScrollPhase::Scroll);
  run_pass(&mut tree);
  assert_eq!(state.scroll_left(), 240.0);
  assert_eq!(state.scroll_x(), 60.0);

  // The same wheel left to right: the same sides.
  let (mut tree, state) = laid_out(Direction::Ltr);
  tree.scroll(10.0, 10.0, -60.0, 0.0, ScrollPhase::Scroll);
  run_pass(&mut tree);
  assert_eq!((state.scroll_left(), state.scroll_x()), (60.0, 60.0));
}

#[test]
fn a_page_is_counted_from_the_start() {
  let (mut tree, state) = laid_out(Direction::Rtl);
  assert_eq!(state.page().0, 0);
  state.set_scroll(200.0, 0.0);
  run_pass(&mut tree);
  assert_eq!(state.page().0, 2);
  state.scroll_to_end_pending();
  run_pass(&mut tree);
  assert_eq!(state.page().0, 3);
}

fn bars(direction: Direction, placement: ScrollBarPlacement) -> (Tree, ScrollState, ScrollBarStyle) {
  let style = ScrollBarStyle {
    visible: ScrollBarVisibility::Always,
    placement,
    width: 8.0,
    padding: 0.0,
    edge_inset: Some(0.0),
    end_inset: Some(0.0),
    ..Default::default()
  };
  let state = ScrollState::new();
  let mut tree = Tree::new();
  tree.set_root(
    ScrollBoth::new(
      Row::new()
        .spacing(0.0)
        .child(Rect::new(150.0, 300.0).background(FIRST))
        .child(Rect::new(150.0, 300.0).background(LAST)),
    )
    .with_scroll_state(state.clone())
    .scrollbar(style.clone())
    .size(200.0, 100.0)
    .direction(direction),
  );
  run_pass(&mut tree);
  (tree, state, style)
}

#[test]
fn the_bar_down_is_at_the_left_right_to_left() {
  let (_tree, state, style) = bars(Direction::Rtl, ScrollBarPlacement::Overlay);
  let down = state
    .scrollbar_geometry_for_axis(ScrollAxis::Vertical, &style)
    .expect("the bar down");
  assert_eq!(down.track_x, 0.0, "at the end of a line, which is the left");
  let across = state
    .scrollbar_geometry_for_axis(ScrollAxis::Horizontal, &style)
    .expect("the bar across");
  assert_eq!(
    across.track_x, 8.0,
    "the bar across starts after the corner the two share"
  );
  assert_eq!(across.track_x + across.track_width, 200.0);
  // At its start the content is at its right edge, and so is the thumb.
  assert!(
    (across.thumb_x + across.thumb_width - 200.0).abs() < 0.01,
    "{}",
    across.thumb_x
  );

  let (_tree, state, style) = bars(Direction::Ltr, ScrollBarPlacement::Overlay);
  let down = state
    .scrollbar_geometry_for_axis(ScrollAxis::Vertical, &style)
    .expect("the bar down");
  assert_eq!(down.track_x, 192.0, "left to right it is where it was");
  let across = state
    .scrollbar_geometry_for_axis(ScrollAxis::Horizontal, &style)
    .expect("the bar across");
  assert_eq!((across.track_x, across.track_x + across.track_width), (0.0, 192.0));
}

#[test]
fn a_bar_down_with_a_lane_of_its_own_has_it_at_the_left() {
  let (mut tree, state, style) = bars(Direction::Rtl, ScrollBarPlacement::Reserved);
  assert_eq!(state.viewport_width(), 192.0);
  let down = state
    .scrollbar_geometry_for_axis(ScrollAxis::Vertical, &style)
    .expect("the bar down");
  assert_eq!(down.track_x, 0.0);
  // The content is 300 wide in a viewport of 192 that starts after the lane: at its start its right edge is
  // the container's, 200.
  assert_eq!(state.scroll_left(), 108.0);
  assert_eq!(
    left_of(&mut tree, FIRST),
    50.0,
    "the first box ends at the right edge: 200 less its 150"
  );
  assert_eq!(left_of(&mut tree, LAST), -100.0);
  state.scroll_to_end_pending();
  run_pass(&mut tree);
  assert_eq!(
    left_of(&mut tree, LAST),
    8.0,
    "at its end the content starts after the lane"
  );

  let (mut tree, _state, _style) = bars(Direction::Ltr, ScrollBarPlacement::Reserved);
  assert_eq!(
    left_of(&mut tree, FIRST),
    0.0,
    "left to right the lane is at the right, as it was"
  );
}
