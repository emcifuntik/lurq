//! A document in an app that runs right to left: what its paragraphs draw round their text (an indent, a number,
//! a bar, a table's cells and lines, a task's box) is the mirror of what it is left to right, and its words are
//! found where they are drawn.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, events::MouseButton},
  components::MarkdownProps,
  layout::{Direction, quad::QuadContent},
};

use super::links::{MarkdownRoot, bounds_of, pass, quads};
use crate::support::{TestSurface, pointer_click};

const WIDTH: f32 = 400.0;

fn mounted(direction: Direction, props: MarkdownProps) -> (App, Tree) {
  let mut app = App::new();
  app.set_direction(direction);
  let mut tree = Tree::new();
  tree.mount_root::<MarkdownRoot>(&mut app, props.width(WIDTH));
  tree.pass(&mut app, &TestSurface);
  (app, tree)
}

/// Where the words `text` are drawn in `source`, in a document that runs in `direction`: their left edge and their
/// right one.
fn sides(direction: Direction, source: &str, text: &str) -> (f32, f32) {
  let (_app, mut tree) = mounted(direction, MarkdownProps::new(source));
  let words = bounds_of(&mut tree, text);
  (words.x, words.x + words.width)
}

/// The rectangles a document of `source` draws, sorted: a bar, a fill, a line, a box.
fn drawn(direction: Direction, source: &str) -> Vec<[i32; 4]> {
  let (_app, tree) = mounted(direction, MarkdownProps::new(source));
  let mut rects: Vec<[i32; 4]> = quads(&tree)
    .into_iter()
    .filter(|quad| matches!(quad.content, QuadContent::Rect { .. }))
    .map(|quad| [quad.x, quad.y, quad.width, quad.height].map(|value| (value * 4.0).round() as i32))
    .collect();
  rects.sort();
  rects
}

/// `rects` turned over across a document of [`WIDTH`].
fn turned(mut rects: Vec<[i32; 4]>) -> Vec<[i32; 4]> {
  for rect in &mut rects {
    rect[0] = (WIDTH * 4.0) as i32 - rect[0] - rect[2];
  }
  rects.sort();
  rects
}

fn near(a: f32, b: f32, what: &str) {
  assert!((a - b).abs() < 0.51, "{what}: {a} is not {b}");
}

/// The words `text` are as far from the right edge right to left as they are from the left one left to right.
fn is_turned(source: &str, text: &str) {
  let (left, right) = sides(Direction::Ltr, source, text);
  let (turned_left, turned_right) = sides(Direction::Rtl, source, text);
  near(turned_right, WIDTH - left, &format!("where {text:?} starts"));
  near(turned_left, WIDTH - right, &format!("where {text:?} ends"));
}

#[test]
fn a_paragraph_starts_at_the_right() {
  let (left, _) = sides(Direction::Ltr, "Saved\n", "Saved");
  let (_, right) = sides(Direction::Rtl, "Saved\n", "Saved");
  near(left, 0.0, "at the left, left to right");
  near(right, WIDTH, "at the right, right to left");
}

#[test]
fn an_item_is_indented_from_the_right_with_its_number_before_it() {
  let source = "1. one\n2. two\n\n- dot\n  - ring\n";
  for words in ["one", "two", "dot", "ring", "1.", "2."] {
    is_turned(source, words);
  }
  // The number stands before its item: to the right of it.
  let (_, item) = sides(Direction::Rtl, source, "one");
  let (number, _) = sides(Direction::Rtl, source, "1.");
  assert!(
    number > item,
    "the number {number} is past the item's right edge {item}"
  );
  // A bullet's dot, and the ring of the item in it, are turned with them.
  assert_eq!(drawn(Direction::Rtl, source), turned(drawn(Direction::Ltr, source)));
}

#[test]
fn a_quote_has_its_bar_at_the_right_and_a_rule_is_as_wide_as_it_was() {
  let source = "> Said once.\n\n---\n\nAfter\n";
  is_turned(source, "Said once.");
  let (ltr, rtl) = (drawn(Direction::Ltr, source), drawn(Direction::Rtl, source));
  assert!(!ltr.is_empty(), "the quote's bar and the rule are drawn");
  assert_eq!(rtl, turned(ltr));
}

#[test]
fn a_tables_first_column_is_its_rightmost() {
  let source = "| a | b |\n| --- | ---: |\n| 1 | 2 |\n| 3 | 4 |\n";
  let (a, _) = sides(Direction::Rtl, source, "a");
  let (b, _) = sides(Direction::Rtl, source, "b");
  assert!(b < a, "the second column {b} is left of the first {a}");
  // A cell that says no side is at its start, and one that says the right is at the right in both.
  is_turned(source, "a");
  is_turned(source, "1");
  let (_, said_right) = sides(Direction::Ltr, source, "2");
  let (_, kept) = sides(Direction::Rtl, source, "2");
  let column = WIDTH / 2.0;
  // The second column is the right half left to right, and the left half right to left.
  near(
    WIDTH - said_right,
    column - kept,
    "as far from its cell's right edge in both",
  );
  // The header's fill, the stripes and the lines between the cells.
  assert_eq!(drawn(Direction::Rtl, source), turned(drawn(Direction::Ltr, source)));
}

#[test]
fn a_tasks_box_is_at_the_right_of_its_words_and_takes_a_press_there() {
  let source = "- [x] done\n- [ ] open\n";
  is_turned(source, "open");
  assert_eq!(drawn(Direction::Rtl, source), turned(drawn(Direction::Ltr, source)));

  let told = Arc::new(Mutex::new(Vec::new()));
  let heard = told.clone();
  let (mut app, mut tree) = mounted(
    Direction::Rtl,
    MarkdownProps::new(source).on_task_change(move |index, checked| heard.lock().unwrap().push((index, checked))),
  );
  // The box is 10 before the task's words, 14 square: past their right edge.
  let open = bounds_of(&mut tree, "open");
  pointer_click(
    &mut tree,
    open.x + open.width + 18.0,
    open.y + open.height / 2.0,
    MouseButton::Left,
  );
  pass(&mut app, &mut tree);
  assert_eq!(told.lock().unwrap().as_slice(), [(1, true)]);
}

#[test]
fn a_selection_dragged_over_turned_items_copies_them() {
  let source = "- dot\n  - ring\n";
  let (app, mut tree) = mounted(Direction::Rtl, MarkdownProps::new(source).selectable(true));
  let dot = bounds_of(&mut tree, "dot");
  let ring = bounds_of(&mut tree, "ring");
  let mut page = crate::support::selection::Page::without_inks(app, tree, 1.0);
  // From before the first item's words to after the second's, as they read: their paragraphs run left to right.
  page.drag(
    (dot.x + 1.0, dot.y + dot.height / 2.0),
    (ring.x + ring.width - 1.0, ring.y + ring.height / 2.0),
  );
  assert_eq!(page.selected().as_deref(), Some("- dot\n- ring"));
}

#[test]
fn a_document_left_to_right_is_as_it_was() {
  // Nothing is turned where nothing asks: the layout of a direction that is the default is the one with none.
  let source = "1. one\n\n> Said once.\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n";
  let (_app, tree) = mounted(Direction::Ltr, MarkdownProps::new(source));
  let mut app = App::new();
  let mut plain = Tree::new();
  plain.mount_root::<MarkdownRoot>(&mut app, MarkdownProps::new(source).width(WIDTH));
  plain.pass(&mut app, &TestSurface);
  let rects = |tree: &Tree| {
    quads(tree)
      .into_iter()
      .filter(|quad| matches!(quad.content, QuadContent::Rect { .. }))
      .map(|quad| (quad.x, quad.y, quad.width, quad.height))
      .collect::<Vec<_>>()
  };
  assert_eq!(rects(&tree), rects(&plain));
}
