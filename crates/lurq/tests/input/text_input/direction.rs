//! A text input and the direction: its text starts at the side its element's direction starts at, an empty one
//! has its caret there, and an arrow moves the caret the way the paragraph it is in runs.

use lurq::{
  app::{Tree, events::MouseButton},
  components::{Column, TextInput, TextInputController},
  core::Signal,
  layout::{Direction, text_style::TextAlign},
};

use crate::support::run_pass;

const HEBREW: &str = "שלום עולם";

/// A focused input 200 wide on `value`, in a column that runs in `direction`, with its caret at the start of
/// its value.
fn field(value: &str, direction: Direction, more: impl FnOnce(TextInput) -> TextInput) -> (Tree, TextInputController) {
  let controller = TextInputController::new();
  let input = more(
    TextInput::new(Signal::new(value.to_owned()))
      .controller(controller.clone())
      .id("field")
      .width(200.0),
  );
  let mut tree = Tree::new();
  tree.set_root(Column::new().width(300.0).direction(direction).child(input));
  run_pass(&mut tree);
  let (x, y) = tree
    .get_element_by_id_mut("field")
    .and_then(|input| input.bounds())
    .expect("the input is laid out")
    .center();
  tree.mouse_down(x, y, MouseButton::Left);
  tree.mouse_up(x, y, MouseButton::Left);
  key(&mut tree, "Home");
  (tree, controller)
}

fn key(tree: &mut Tree, key: &str) {
  tree.key_down(key.to_owned(), key.to_owned(), false, false, false);
  tree.key_up(key.to_owned(), key.to_owned(), false, false, false);
  run_pass(tree);
}

fn word_key(tree: &mut Tree, key: &str) {
  let (ctrl, alt) = if cfg!(target_vendor = "apple") {
    (false, true)
  } else {
    (true, false)
  };
  tree.key_down(key.to_owned(), key.to_owned(), false, ctrl, alt);
  tree.key_up(key.to_owned(), key.to_owned(), false, ctrl, alt);
  run_pass(tree);
}

fn caret(controller: &TextInputController) -> usize {
  controller.selection().expect("the input is mounted").caret
}

#[test]
fn an_arrow_moves_the_caret_the_way_its_paragraph_runs() {
  // Left to right, as it was.
  let (mut tree, input) = field("abc", Direction::Ltr, |input| input);
  assert_eq!(caret(&input), 0);
  key(&mut tree, "ArrowRight");
  assert_eq!(caret(&input), 1);
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 0);
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 0, "it is at its start");

  // Hebrew runs right to left wherever it is typed: the next letter is to the left.
  let (mut tree, input) = field(HEBREW, Direction::Ltr, |input| input);
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 2, "one letter on, two bytes");
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 4);
  key(&mut tree, "ArrowRight");
  assert_eq!(caret(&input), 2, "and the arrow that points right goes back");

  // A Latin line in a right-to-left input still runs left to right.
  let (mut tree, input) = field("abc", Direction::Rtl, |input| input);
  key(&mut tree, "ArrowRight");
  assert_eq!(caret(&input), 1);
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 0);
}

#[test]
fn a_line_that_says_no_direction_runs_as_its_input_does() {
  // Digits have none of their own.
  let (mut tree, input) = field("123", Direction::Rtl, |input| input);
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 1, "right to left the left arrow goes on");
  let (mut tree, input) = field("123", Direction::Ltr, |input| input);
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 0);
  key(&mut tree, "ArrowRight");
  assert_eq!(caret(&input), 1);
}

#[test]
fn each_line_of_an_input_of_many_runs_its_own_way() {
  let value = format!("abc\n{HEBREW}");
  let (mut tree, input) = field(&value, Direction::Ltr, |input| input.multiline());
  key(&mut tree, "ArrowRight");
  assert_eq!(caret(&input), 1, "the first line is Latin");
  // Onto the second line, which is Hebrew.
  input.select(4, 4).expect("the place is in the text");
  run_pass(&mut tree);
  key(&mut tree, "ArrowLeft");
  assert_eq!(caret(&input), 6, "there the left arrow goes on");
}

#[test]
fn a_word_move_and_a_selection_let_go_follow_the_paragraph_too() {
  let (mut tree, input) = field(HEBREW, Direction::Ltr, |input| input);
  word_key(&mut tree, "ArrowLeft");
  assert!(caret(&input) >= 8, "past the first word: {}", caret(&input));
  word_key(&mut tree, "ArrowRight");
  assert_eq!(caret(&input), 0, "and back to its start");

  // A selection let go with an arrow leaves the caret at the end the arrow points at: the left one is the
  // end of what is selected, in a paragraph that runs right to left.
  input.select(0, 8).expect("the range is in the text");
  run_pass(&mut tree);
  key(&mut tree, "ArrowLeft");
  let selection = input.selection().unwrap();
  assert_eq!((selection.caret, selection.anchor), (8, None));
  input.select(0, 8).unwrap();
  run_pass(&mut tree);
  key(&mut tree, "ArrowRight");
  assert_eq!(caret(&input), 0);
}

/// Where the caret before `byte` stands, from the start of the text's box.
fn caret_x(controller: &TextInputController, byte: usize) -> f32 {
  controller.caret_point(byte).expect("the input is laid out").x
}

#[test]
fn the_text_of_an_input_starts_where_its_direction_does() {
  let (_tree, ltr) = field("ab", Direction::Ltr, |input| input);
  assert_eq!(caret_x(&ltr, 0), 0.0, "left to right the text starts at the left");
  assert!(caret_x(&ltr, 2) > caret_x(&ltr, 0));

  let (_tree, rtl) = field("ab", Direction::Rtl, |input| input);
  let (start, end) = (caret_x(&rtl, 0), caret_x(&rtl, 2));
  assert!(
    start > 100.0,
    "right to left it is at the right of a box 200 wide: {start}"
  );
  assert!(
    end > start,
    "and still reads left to right, being Latin: {start} to {end}"
  );
  assert!(
    (end - start - (caret_x(&ltr, 2) - caret_x(&ltr, 0))).abs() < 0.5,
    "as wide as it was"
  );

  // Told a side, it is at that side in either direction; told its end, at the left right to left.
  let (_tree, left) = field("ab", Direction::Rtl, |input| input.text_align(TextAlign::Left));
  assert_eq!(caret_x(&left, 0), 0.0);
  let (_tree, end) = field("ab", Direction::Rtl, |input| input.text_align(TextAlign::End));
  assert_eq!(caret_x(&end, 0), 0.0);
  let (_tree, end) = field("ab", Direction::Ltr, |input| input.text_align(TextAlign::End));
  assert!(caret_x(&end, 0) > 100.0);
}

#[test]
fn an_empty_input_has_its_caret_where_its_text_would_start() {
  let (_tree, ltr) = field("", Direction::Ltr, |input| input);
  assert_eq!(caret_x(&ltr, 0), 0.0);
  let (_tree, rtl) = field("", Direction::Rtl, |input| input);
  let (_tree, typed) = field("ab", Direction::Rtl, |input| input);
  assert!(
    (caret_x(&rtl, 0) - caret_x(&typed, 2)).abs() < 1.5,
    "where the text typed into it ends: {} and {}",
    caret_x(&rtl, 0),
    caret_x(&typed, 2)
  );
  let (_tree, centered) = field("", Direction::Ltr, |input| input.text_align(TextAlign::Center));
  let middle = caret_x(&centered, 0);
  assert!(
    middle > 50.0 && middle < caret_x(&rtl, 0),
    "a centered one has it in the middle: {middle}"
  );
}
