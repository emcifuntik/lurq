use super::*;

fn area(x: f32, y: f32, width: f32, height: f32) -> ImeCursorArea {
  ImeCursorArea { x, y, width, height }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
  NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

#[test]
fn a_caret_and_its_input_are_in_the_views_points() {
  let place = CaretPlace::new(area(10.5, 20.0, 1.0, 18.0), Some((4.0, 16.0, 200.0, 26.0)));
  assert_eq!(place.caret, rect(10.5, 20.0, 1.0, 18.0));
  assert_eq!(place.field, rect(4.0, 16.0, 200.0, 26.0));
}

#[test]
fn an_input_not_painted_yet_is_taken_to_be_its_caret() {
  let place = CaretPlace::new(area(10.0, 20.0, 2.0, 18.0), None);
  assert_eq!(place.field, place.caret);
}

#[test]
fn a_caret_is_never_empty() {
  let place = CaretPlace::new(area(0.0, 0.0, 0.0, 0.0), Some((0.0, 0.0, 0.0, 0.0)));
  assert_eq!(place.caret.size, NSSize::new(1.0, 1.0));
  assert_eq!(place.field.size, NSSize::new(1.0, 1.0));
}
