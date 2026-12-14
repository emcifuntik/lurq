//! A slider across that is laid out right to left has its least value at the right: a press further left is a
//! greater value, and the arrow that points left steps up. One that goes down is as it was.

use lurq::{
  app::{Tree, events::MouseButton},
  components::Slider,
  core::Signal,
  layout::Direction,
};

use crate::support::{pointer_click, run_pass};

fn slider(direction: Direction, start: i32) -> (Tree, Signal<i32>, (f32, f32, f32, f32)) {
  let value = Signal::new(start);
  let mut tree = Tree::new();
  tree.set_root(
    Slider::new(value.clone())
      .range(0, 10)
      .width(100.0)
      .direction(direction),
  );
  run_pass(&mut tree);
  let rect = tree.find_element(|_| true).expect("the slider is laid out").bounds();
  (tree, value, (rect.x, rect.y, rect.width, rect.height))
}

#[test]
fn a_press_at_the_left_end_is_the_greatest_value_right_to_left() {
  let (mut tree, value, (x, y, width, height)) = slider(Direction::Rtl, 0);
  pointer_click(&mut tree, x + 1.0, y + height / 2.0, MouseButton::Left);
  assert_eq!(value.get(), 10);
  pointer_click(&mut tree, x + width - 1.0, y + height / 2.0, MouseButton::Left);
  assert_eq!(value.get(), 0, "the least value is where the line starts, at the right");

  // Left to right, as it was.
  let (mut tree, value, (x, y, width, height)) = slider(Direction::Ltr, 0);
  pointer_click(&mut tree, x + width - 1.0, y + height / 2.0, MouseButton::Left);
  assert_eq!(value.get(), 10);
}

#[test]
fn the_arrow_that_points_left_steps_up_right_to_left() {
  let (mut tree, value, (x, y, width, height)) = slider(Direction::Rtl, 5);
  // A press in the middle focuses it at 5.
  pointer_click(&mut tree, x + width / 2.0, y + height / 2.0, MouseButton::Left);
  let at = value.get();
  tree.key_down("ArrowLeft".to_owned(), "ArrowLeft".to_owned(), false, false, false);
  assert_eq!(value.get(), at + 1);
  tree.key_down("ArrowRight".to_owned(), "ArrowRight".to_owned(), false, false, false);
  assert_eq!(value.get(), at);
  // Up and down are more and less in either direction.
  tree.key_down("ArrowUp".to_owned(), "ArrowUp".to_owned(), false, false, false);
  assert_eq!(value.get(), at + 1);
  tree.key_down("ArrowDown".to_owned(), "ArrowDown".to_owned(), false, false, false);
  assert_eq!(value.get(), at);
}
