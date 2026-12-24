//! A multiline input whose text ends with a line break has an empty row after it, and the end of the text is there:
//! its caret stands where the row's text would start.

use lurq::{
  app::{App, Tree, events::MouseButton},
  components::{Column, TextInput, TextInputController},
  core::Signal,
  layout::{Direction, text_style::TextAlign},
};

use crate::support::{caret_width, render_pass_with_app};

const WIDTH: f32 = 300.0;

struct Editor {
  tree: Tree,
  app: App,
  value: Signal<String>,
  controller: TextInputController,
}

impl Editor {
  /// A focused multiline input `WIDTH` wide at the window's corner, with the caret at the end of `text`.
  fn new(text: &str, align: TextAlign, direction: Direction) -> Self {
    let value = Signal::new(text.to_owned());
    let controller = TextInputController::new();
    let mut tree = Tree::new();
    tree.resize(400, 600);
    tree.set_root(
      Column::new().width(WIDTH).direction(direction).child(
        TextInput::new(value.clone())
          .controller(controller.clone())
          .text_align(align)
          .id("editor")
          .rows(1, 80)
          .width(WIDTH),
      ),
    );
    let mut editor = Self {
      tree,
      app: App::new(),
      value,
      controller,
    };
    editor.render();
    editor.tree.get_element_by_id_mut("editor").unwrap().focus();
    editor.render();
    editor
  }

  fn render(&mut self) {
    render_pass_with_app(&mut self.tree, &mut self.app);
  }

  fn key(&mut self, key: &str) {
    self.tree.key_down(key.into(), key.into(), false, false, false);
    self.tree.key_up(key.into(), key.into(), false, false, false);
    self.render();
  }

  /// Where the caret is drawn.
  fn caret(&mut self) -> (f32, f32) {
    let area = self.tree.ime_cursor_area().expect("the focused input places its caret");
    (area.x, area.y)
  }

  /// A point `x` from the left of the input, on its last row.
  fn on_last_row(&mut self, x: f32) -> (f32, f32) {
    let bounds = self.tree.get_element_by_id_mut("editor").unwrap().bounds().unwrap();
    (bounds.x + x, bounds.y + bounds.height - 4.0)
  }

  /// The caret and the other end of the selection.
  fn selection(&self) -> (usize, Option<usize>) {
    let selection = self.controller.selection().unwrap();
    (
      selection.caret,
      selection.anchor.filter(|anchor| *anchor != selection.caret),
    )
  }
}

/// The ways a text is aligned, and the side of its box each starts an empty row at.
const SIDES: [(TextAlign, Direction, f32); 4] = [
  (TextAlign::Start, Direction::Ltr, 0.0),
  (TextAlign::Center, Direction::Ltr, WIDTH / 2.0),
  (TextAlign::Right, Direction::Ltr, WIDTH),
  (TextAlign::Start, Direction::Rtl, WIDTH),
];

#[test]
fn the_caret_after_enter_stands_at_the_start_of_the_new_row() {
  for (align, direction, start) in SIDES {
    let mut editor = Editor::new("", align, direction);
    assert_eq!(editor.caret().0, start, "{align:?} {direction:?}: an empty input");
    for key in ["a", "b", "c", "d"] {
      editor.key(key);
    }
    let first_row = editor.caret().1;

    editor.key("Enter");
    let (x, second_row) = editor.caret();
    assert_eq!(x, start, "{align:?} {direction:?}: after the first Enter");
    assert!(second_row > first_row);

    editor.key("e");
    assert_eq!(editor.caret().1, second_row, "a letter is typed where the caret stood");

    editor.key("Enter");
    let (x, third_row) = editor.caret();
    assert_eq!(x, start, "{align:?} {direction:?}: after Enter on the second row");
    editor.key("Enter");
    let (x, fourth_row) = editor.caret();
    assert_eq!(x, start, "{align:?} {direction:?}: after Enter on an empty row");
    assert!(first_row < second_row && second_row < third_row && third_row < fourth_row);
    assert_eq!(editor.value.get(), "abcd\ne\n\n");
  }
}

#[test]
fn the_caret_after_any_last_break_stands_at_the_start_of_its_row() {
  // The last is long enough for its carets to be kept by the paragraph.
  let texts = ["abcd".to_owned(), "שלום".to_owned(), "abcd efgh\n".repeat(120) + "abcd"];
  for (align, direction, start) in SIDES {
    for text in &texts {
      for line_break in ["\n", "\r\n", "\n\r", "\r"] {
        let mut editor = Editor::new(&format!("{text}{line_break}"), align, direction);
        assert_eq!(
          editor.caret().0,
          start,
          "{align:?} {direction:?}: {} bytes and {line_break:?}",
          text.len()
        );
      }
    }
  }
}

#[test]
fn a_selection_up_to_a_last_break_covers_the_row_it_ends() {
  let selected = |text: &str, align, direction| {
    let mut editor = Editor::new(text, align, direction);
    editor.controller.select(0, text.len()).unwrap();
    editor.render();
    let rects = editor.controller.selection_rects().unwrap();
    rects
      .iter()
      .map(|rect| (rect.x, rect.y, rect.width))
      .collect::<Vec<_>>()
  };
  for (align, direction, _) in SIDES {
    let row = selected("abcd", align, direction);
    assert!(row.len() == 1 && row[0].2 > 20.0, "{row:?}");
    assert_eq!(selected("abcd\n", align, direction), row, "{align:?} {direction:?}");
  }
}

#[test]
fn an_arrow_up_from_the_empty_row_goes_to_the_side_the_caret_is_at() {
  for (align, direction, byte) in [
    (TextAlign::Start, Direction::Ltr, 0),
    (TextAlign::Right, Direction::Ltr, 4),
    (TextAlign::Start, Direction::Rtl, 4),
  ] {
    let mut editor = Editor::new("abcd\n", align, direction);
    editor.key("ArrowUp");
    assert_eq!(editor.selection().0, byte, "{align:?} {direction:?}");
  }
}

#[test]
fn a_masked_break_is_a_mark_and_makes_no_row() {
  let caret = |text: &str| {
    let mut tree = Tree::new();
    let mut app = App::new();
    let input = TextInput::new(Signal::new(text.to_owned())).mask().id("editor");
    tree.set_root(Column::new().child(input.rows(1, 8).width(WIDTH)));
    render_pass_with_app(&mut tree, &mut app);
    tree.get_element_by_id_mut("editor").unwrap().focus();
    // An input method is told no place in a masked input: its caret is read from what is painted.
    let painted = render_pass_with_app(&mut tree, &mut app);
    let caret = painted.rects.iter().find(|rect| rect.width == caret_width());
    caret.map(|rect| (rect.x, rect.y)).expect("the caret is painted")
  };
  assert_eq!(caret("ab\n"), caret("abc"));
}

#[test]
fn a_press_on_the_empty_row_puts_the_caret_there() {
  for (align, direction, _) in SIDES {
    for text in ["abcd\n", "abcd\n\n", "abcd\r\n", "\n"] {
      for x in [2.0, WIDTH / 2.0, WIDTH - 2.0] {
        let mut editor = Editor::new(text, align, direction);
        editor.controller.select(0, 0).unwrap();
        editor.render();
        let (x, y) = editor.on_last_row(x);
        editor.tree.mouse_down(x, y, MouseButton::Left);
        editor.tree.mouse_up(x, y, MouseButton::Left);
        editor.render();
        let place = format!("{align:?} {direction:?} {text:?} at {x}");
        assert_eq!(editor.selection(), (text.len(), None), "{place}");
        editor.key("e");
        assert_eq!(editor.value.get(), format!("{text}e"), "{place}");
      }
    }
  }
}

#[test]
fn a_press_on_a_row_above_the_empty_one_stays_on_it() {
  let mut editor = Editor::new("abcd\n", TextAlign::Start, Direction::Ltr);
  let (_, y) = editor.on_last_row(0.0);
  for (x, byte) in [(1.0, 0), (WIDTH - 2.0, 4)] {
    editor.tree.mouse_down(x, y - 19.2, MouseButton::Left);
    editor.tree.mouse_up(x, y - 19.2, MouseButton::Left);
    editor.render();
    assert_eq!(editor.selection(), (byte, None));
  }
}

#[test]
fn a_drag_onto_the_empty_row_selects_the_break() {
  let mut editor = Editor::new("abcd\n", TextAlign::Start, Direction::Ltr);
  let (x, y) = editor.on_last_row(1.0);
  editor.tree.mouse_down(x, y - 19.2, MouseButton::Left);
  editor.render();
  editor.tree.mouse_move(x, y);
  editor.render();
  editor.tree.mouse_up(x, y, MouseButton::Left);
  editor.render();
  assert_eq!(editor.selection(), (5, Some(0)));
}

#[test]
fn the_point_of_the_end_of_the_text_is_on_the_empty_row() {
  for (align, direction, start) in SIDES {
    let mut editor = Editor::new("abcd\n", align, direction);
    let above = editor.controller.caret_point(4).unwrap();
    let end = editor.controller.caret_point(5).unwrap();
    assert_eq!(end.x, start, "{align:?} {direction:?}");
    assert!((end.y - above.y - 19.2).abs() < 0.1, "{} and {}", above.y, end.y);

    // What an edit's own render reads: the row is where it was laid out, though the text goes on there now.
    editor.tree.key_down("@".into(), "@".into(), false, false, false);
    assert_eq!(editor.value.get(), "abcd\n@");
    let before_layout = editor.controller.caret_point(5).unwrap();
    assert_eq!((before_layout.x, before_layout.y), (end.x, end.y));
  }
}
