//! An editor that hears late what it is told, as Android's does, and an input of a real tree ([`EditorSync`]).

use std::{cell::RefCell, ops::Range};

use super::editor_sync::{Editor, EditorSync, EditorText};
use crate::{
  app::{
    App, Tree,
    component::Component,
    ctx::Ctx,
    events::{EditCommand, KeyboardEvent, TextInputEvent, TouchPhase},
  },
  components::{Column, TextInput},
  core::Signal,
  node::Element,
  ui::InputOtp,
};

/// The editor of the system: it has what it was told once [`Self::hear`] ran, and says nothing until then.
#[derive(Default)]
struct Keyboard {
  has: EditorText,
  told: Option<EditorText>,
}

impl Editor for Keyboard {
  fn read(&self) -> Option<EditorText> {
    self.told.is_none().then(|| self.has.clone())
  }

  fn tell(&mut self, text: EditorText) {
    self.told = Some(text);
  }
}

impl Keyboard {
  fn hear(&mut self) {
    if let Some(told) = self.told.take() {
      let units = told.text.encode_utf16().count();
      assert!(units <= 5000, "Android's editor of one line would cut it: {units}");
      self.has = told;
    }
  }

  /// Puts `text` in the place of the selection, as a key does.
  fn press(&mut self, text: &str) {
    let selection = self.has.selection.clone();
    self.replace(selection, text);
  }

  fn backspace(&mut self) {
    let Range { start, end } = self.has.selection.clone();
    self.replace(if start == end { start - 1..end } else { start..end }, "");
  }

  fn replace(&mut self, range: Range<usize>, text: &str) {
    let mut units: Vec<u16> = self.has.text.encode_utf16().collect();
    let caret = range.start + text.encode_utf16().count();
    units.splice(range, text.encode_utf16());
    self.has = EditorText {
      text: String::from_utf16(&units).unwrap(),
      selection: caret..caret,
    };
  }
}

type Make = Box<dyn Fn(Signal<String>) -> Element>;

thread_local! {
  /// The input of the test on this thread, and its value.
  static INPUT: RefCell<Option<(Signal<String>, Make)>> = const { RefCell::new(None) };
}

struct Scene;

impl Component for Scene {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    INPUT.with(|input| {
      let input = input.borrow();
      let (value, make) = input.as_ref().unwrap();
      Column::new().width(300.0).child(make(value.clone()))
    })
  }
}

struct Phone {
  app: App,
  tree: Tree,
  value: Signal<String>,
  keyboard: Keyboard,
  sync: EditorSync,
}

impl Phone {
  /// `make` with the focus and the caret at the end of `text`, and a keyboard that has heard of it.
  fn new<E: Into<Element>>(text: &str, make: impl Fn(Signal<String>) -> E + 'static) -> Self {
    let value = Signal::new(text.to_owned());
    INPUT.with(|input| *input.borrow_mut() = Some((value.clone(), Box::new(move |value| make(value).into()))));
    let (mut app, mut tree) = (App::new(), Tree::new());
    tree.resize(400, 400);
    tree.mount_root::<Scene>(&mut app, ());
    tree.pass_headless(&mut app);
    tree.finger(1, TouchPhase::Start, 10.0, 10.0, None);
    tree.finger(1, TouchPhase::End, 10.0, 10.0, None);
    assert!(tree.text_input_snapshot().is_some(), "a tap gives it the focus");
    tree.text_input_select(text.len()..text.len());
    let mut phone = Self {
      app,
      tree,
      value,
      keyboard: Keyboard::default(),
      sync: EditorSync::default(),
    };
    phone.sync.start(&mut phone.keyboard, &phone.tree);
    phone.settle();
    phone
  }

  fn turn(&mut self) {
    self.sync.turn(&mut self.keyboard, &mut self.tree);
    self.tree.pass_headless(&mut self.app);
  }

  /// Turns until both have heard of each other, and have the same.
  fn settle(&mut self) {
    for _ in 0..4 {
      self.keyboard.hear();
      self.turn();
    }
    assert_eq!(self.keyboard.told, None, "they come to agree");
  }

  fn text(&self) -> String {
    self.value.get()
  }

  fn selection(&self) -> Range<usize> {
    self
      .tree
      .text_input_snapshot()
      .expect("the input has the focus")
      .selection
  }

  fn undo(&mut self) {
    self.tree.keyboard_edit(EditCommand::Undo);
  }
}

fn line(value: Signal<String>) -> TextInput {
  TextInput::new(value).single_line()
}

#[test]
fn letters_a_correction_and_an_emoji_are_typed() {
  let mut phone = Phone::new("", line);
  for letter in "превет".chars() {
    phone.keyboard.press(&letter.to_string());
    phone.turn();
  }
  phone.keyboard.replace(0..6, "привет ");
  phone.turn();
  phone.keyboard.press("👍🏽");
  phone.turn();
  assert_eq!(phone.text(), "привет 👍🏽");
  assert_eq!(phone.keyboard.told, None, "the keyboard is left to its word");

  phone.tree.text_input_select(0..0);
  phone.turn();
  phone.keyboard.hear();
  phone.keyboard.press("О");
  phone.turn();
  assert_eq!(phone.text(), "Опривет 👍🏽");
}

#[test]
fn an_editor_that_has_not_heard_yet_types_nothing() {
  let mut phone = Phone::new("", line);
  phone.keyboard.press("secret");
  phone.turn();
  assert_eq!(phone.text(), "secret");

  // A chat's box, emptied as its message goes. The editor has the message still.
  phone.value.set(String::new());
  phone.turn();
  phone.turn();
  assert_eq!(phone.text(), "", "the message does not come back");

  phone.keyboard.hear();
  phone.keyboard.press("n");
  phone.turn();
  assert_eq!(phone.text(), "n", "the first letter after it counts");
}

#[test]
fn a_long_text_is_edited_where_the_caret_is_and_kept_elsewhere() {
  // More than the 65535 bytes the editor has room for.
  let word = "слово ";
  let long = word.repeat(6000);
  for at in [0, 3000 * word.len(), long.len()] {
    let mut phone = Phone::new(&long, |value| TextInput::new(value).multiline());
    phone.tree.text_input_select(at..at);
    phone.settle();
    phone.keyboard.press("я");
    phone.settle();
    assert!(
      phone.text() == [&long[..at], "я", &long[at..]].concat(),
      "typed at {at}"
    );
  }
}

#[test]
fn backspace_goes_on_past_where_the_text_was_cut_for_the_editor() {
  let long = "ab".repeat(2000);
  let mut phone = Phone::new(&long, line);
  phone.tree.text_input_select(3000..3000);
  phone.settle();
  for _ in 0..1500 {
    phone.keyboard.backspace();
    phone.turn();
    phone.keyboard.hear();
  }
  assert_eq!(phone.text(), long[..2500]);
  assert_eq!(phone.selection(), 1500..1500);
}

#[test]
fn a_long_paste_is_cut_for_the_editor_and_not_for_the_input() {
  let mut phone = Phone::new("", line);
  phone.keyboard.press(&"a".repeat(4990));
  phone.settle();
  phone.keyboard.press("b");
  phone.settle();
  assert_eq!(phone.text(), format!("{}b", "a".repeat(4990)));
}

#[test]
fn a_selection_too_long_for_the_editor_is_replaced_whole() {
  let long = "ab".repeat(6000);
  for (typed, left) in [("a", "aba"), ("", "ab")] {
    let mut phone = Phone::new(&long, line);
    phone.tree.text_input_select(2..long.len() - 2);
    phone.settle();
    if typed.is_empty() {
      phone.keyboard.backspace();
    } else {
      phone.keyboard.press(typed);
    }
    phone.settle();
    assert_eq!(phone.text(), format!("{left}ab"));
  }
  // The caret at its end is behind what the editor was not shown.
  let mut phone = Phone::new(&long, line);
  phone.tree.text_input_select(2..long.len() - 2);
  phone.settle();
  let end = phone.keyboard.has.selection.end;
  phone.keyboard.has.selection = end..end;
  phone.settle();
  assert_eq!(phone.selection(), long.len() - 2..long.len() - 2);
}

#[test]
fn the_caret_stays_where_the_app_puts_it_in_a_text_it_formats() {
  let mut phone = Phone::new("123", |value| {
    line(value).on_input(|event: TextInputEvent| {
      let digits: String = event.new_value.chars().filter(char::is_ascii_digit).collect();
      let mut text = digits.clone();
      if digits.len() > 3 {
        text.insert(digits.len() - 3, ' ');
      }
      event.prevent_default();
      event.value.set(text);
    })
  });
  phone.keyboard.press("4");
  phone.settle();
  assert_eq!(phone.text(), "1 234");
  let caret = phone.selection();
  phone.keyboard.press("5");
  phone.settle();
  assert_eq!(caret, 5..5);
  assert_eq!(phone.text(), "12 345");
}

#[test]
fn backspace_is_the_key_for_one_letter_and_for_a_selection() {
  // It refuses every edit of its input and deletes when it hears the key.
  let mut phone = Phone::new("", InputOtp::new);
  for digit in ["1", "2"] {
    phone.keyboard.press(digit);
    phone.settle();
  }
  phone.keyboard.backspace();
  phone.settle();
  assert_eq!(phone.text(), "1");

  let mut phone = Phone::new("one two 👍🏽", line);
  phone.keyboard.replace(8..12, "");
  phone.settle();
  assert_eq!(phone.text(), "one two ");
  phone.keyboard.replace(4..8, "");
  phone.settle();
  assert_eq!(phone.text(), "one ", "a word deleted at once");
  phone.tree.text_input_select(1..3);
  phone.settle();
  phone.keyboard.backspace();
  phone.settle();
  assert_eq!(phone.text(), "o ");
}

#[test]
fn a_deletion_among_equal_letters_is_the_one_before_the_caret() {
  let mut phone = Phone::new("aaaa", |value| {
    line(value).on_key_down(|event: KeyboardEvent| assert_eq!(event.key, "Backspace"))
  });
  phone.tree.text_input_select(2..2);
  phone.settle();
  phone.keyboard.backspace();
  phone.settle();
  assert_eq!((phone.text().as_str(), phone.selection()), ("aaa", 1..1));
}

#[test]
fn typing_is_one_step_of_undo() {
  let mut phone = Phone::new("", line);
  for letter in "hello".chars() {
    phone.keyboard.press(&letter.to_string());
    phone.turn();
  }
  phone.undo();
  phone.settle();
  assert_eq!(phone.text(), "");
}

#[test]
fn return_is_enter_with_the_letter_that_came_before_it() {
  let sent = Signal::new(Vec::<String>::new());
  let log = sent.clone();
  let mut phone = Phone::new("h", move |value| {
    let (log, bound) = (log.clone(), value.clone());
    TextInput::new(value)
      .multiline()
      .on_key_down(move |event: KeyboardEvent| {
        if event.key == "Enter" {
          event.prevent_default();
          log.update(|sent| sent.push(bound.get()));
          bound.set(String::new());
        }
      })
  });
  phone.keyboard.press("i\n");
  phone.settle();
  assert_eq!(sent.get(), ["hi"]);
  assert_eq!(phone.text(), "");

  let mut phone = Phone::new("", |value| TextInput::new(value).multiline());
  phone.keyboard.press("one\ntwo\n");
  phone.settle();
  assert_eq!(phone.text(), "one\ntwo\n", "several lines are a paste");
}
