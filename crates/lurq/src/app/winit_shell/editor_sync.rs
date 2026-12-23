//! Keeps the text of an editor the system has for its keyboard and the tree's focused text input the same; see
//! `android_text`, whose editor lives on another thread and hears what it is told some time later.
//!
//! [`EditorSync`] holds what both last agreed on. When the editor says something else, the part that changed is
//! edited in the tree; when the tree does (a handler changed or refused the edit, the app set the value, a finger
//! moved the caret), the editor is told.
//!
//! The editor has a limit to its text and cuts what is longer, so of a long text it is shown the part around the
//! selection ([`Shown`]). What it cannot see it cannot delete.

use std::ops::Range;

use super::editor_change::{byte_of, change, utf16_of};
use crate::{app::Tree, node::text_selection::previous_delete_boundary};

/// How much of a long text the editor is shown on either side of the selection, and of the selection itself, in
/// UTF-16 units. `GameActivity`'s editor of one line cuts at 5000, and its buffer has room for 65535 bytes.
const REACH: usize = 1000;
/// The caret this close to where the text was cut asks for the text beyond.
const NEAR: usize = 200;
/// What the editor's text may grow to by typing before it is cut again.
const MOST: usize = 4000;

/// A text and the selection in it, in UTF-16 units and with its start first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct EditorText {
  pub(super) text: String,
  pub(super) selection: Range<usize>,
}

/// The editor of the system's keyboard.
pub(super) trait Editor {
  /// What it has now. `None` while it may not have heard what it was told last: it would say the text from before,
  /// which would be taken for typing.
  fn read(&self) -> Option<EditorText>;
  fn tell(&mut self, text: EditorText);
}

/// The part of the input's text the editor is shown.
#[derive(Debug, Default)]
struct Shown {
  text: String,
  /// In bytes of `text`.
  selection: Range<usize>,
  /// The bytes of the input's text before `text`, and after it.
  head: usize,
  tail: usize,
  /// The bytes left out of a long selection, at its end.
  hidden: usize,
}

impl Shown {
  fn of(text: &str, selection: Range<usize>) -> Self {
    if text.len() <= 3 * REACH {
      return Self {
        text: text.to_owned(),
        selection,
        ..Self::default()
      };
    }
    let start = selection.start - units_back(&text[..selection.start], REACH);
    let end = selection.end + byte_of(&text[selection.end..], REACH);
    let cut = selection.start + byte_of(&text[selection.clone()], REACH);
    Self {
      text: [&text[start..cut], &text[selection.end..end]].concat(),
      selection: selection.start - start..cut - start,
      head: start,
      tail: text.len() - end,
      hidden: selection.end - cut,
    }
  }

  /// Where a byte of the shown text is in the input's.
  fn place(&self, at: usize) -> usize {
    let after_hidden = self.hidden > 0 && at >= self.selection.end;
    self.head + at + if after_hidden { self.hidden } else { 0 }
  }

  /// Whether the shown text is still what `text` has in its place.
  fn is_in(&self, text: &str) -> bool {
    let cut = if self.hidden > 0 {
      self.selection.end
    } else {
      self.text.len()
    };
    let end = text.len().saturating_sub(self.tail);
    text.get(self.head..self.head + cut) == Some(&self.text[..cut])
      && text.get(self.head + cut + self.hidden..end) == Some(&self.text[cut..])
  }

  /// Whether the caret comes to an end of what is shown that is not the text's, or the editor to its limit.
  fn is_used_up(&self) -> bool {
    let before = utf16_of(&self.text, self.selection.start);
    let after = utf16_of(&self.text[self.selection.end..], usize::MAX);
    self.head > 0 && before < NEAR
      || self.tail > 0 && after < NEAR
      || self.text.len() > MOST && utf16_of(&self.text, usize::MAX) > MOST
  }

  /// What the editor made of the text: the range of the shown text it replaced, and with what. `None` when that
  /// cannot be said, for a part of the selection was not shown.
  fn edit<'a>(&self, text: &'a str, caret: usize) -> Option<(Range<usize>, &'a str)> {
    let Range { start, end } = self.selection.clone();
    // Typed over the selection, whatever letters the old and the new text share.
    let typed_over = text
      .strip_prefix(&self.text[..start])
      .and_then(|rest| rest.strip_suffix(&self.text[end..]))
      .filter(|_| start < end);
    match typed_over {
      Some(put) => Some((start..end, put)),
      None => (self.hidden == 0).then(|| change(&self.text, text, caret)),
    }
  }
}

#[derive(Default)]
pub(super) struct EditorSync {
  /// What the editor and the tree agree on.
  shown: Shown,
}

impl EditorSync {
  /// Another input has the focus: the editor is told its text, and what it had is of no interest.
  pub(super) fn start(&mut self, editor: &mut impl Editor, tree: &Tree) {
    if let Some(input) = tree.text_input_snapshot() {
      self.shown = Shown::of(&input.text, input.selection);
      editor.tell(EditorText {
        selection: utf16_of(&self.shown.text, self.shown.selection.start)
          ..utf16_of(&self.shown.text, self.shown.selection.end),
        text: self.shown.text.clone(),
      });
    }
  }

  /// One turn of the shell: makes the editor's edits in the tree, then brings the editor to the tree's input.
  pub(super) fn turn(&mut self, editor: &mut impl Editor, tree: &mut Tree) {
    if let Some(EditorText { text, selection }) = editor.read() {
      let selection = byte_of(&text, selection.start)..byte_of(&text, selection.end);
      if text != self.shown.text || selection != self.shown.selection {
        self.take(tree, text, selection);
      }
    }
    let agree = tree.text_input_snapshot().is_none_or(|input| {
      let Range { start, end } = self.shown.selection.clone();
      self.shown.is_in(&input.text) && input.selection == (self.shown.place(start)..self.shown.place(end))
    });
    if !agree || self.shown.is_used_up() {
      self.start(editor, tree);
    }
  }

  /// The editor has `text` with `selection` in it, where [`Self::shown`] was.
  fn take(&mut self, tree: &mut Tree, text: String, selection: Range<usize>) {
    // The app changed the text meanwhile: the editor's edit is of one that is gone.
    if !tree
      .text_input_snapshot()
      .is_some_and(|input| self.shown.is_in(&input.text))
    {
      return;
    }
    let mut wanted = self.shown.place(selection.start)..self.shown.place(selection.end);
    let edited = text != self.shown.text;
    if edited {
      if let Some((range, put)) = self.shown.edit(&text, selection.end) {
        edit(tree, self.shown.place(range.start)..self.shown.place(range.end), put);
      }
      wanted = self.shown.head + selection.start..self.shown.head + selection.end;
    }
    self.shown.text = text;
    self.shown.selection = selection;
    // The hidden part of a selection is gone with it, or is to be shown: then the editor is told anew.
    self.shown.hidden = 0;
    // The place is one in the editor's text: in one the app made of it, the app has put the caret.
    if tree
      .text_input_snapshot()
      .is_some_and(|input| input.selection != wanted && (!edited || self.shown.is_in(&input.text)))
    {
      tree.text_input_select(wanted);
    }
  }
}

/// Edits the focused input as the keys would: what an app hears of typing, of Backspace and of Enter is what it
/// hears of a keyboard with keys, and typing is one step of undo.
fn edit(tree: &mut Tree, range: Range<usize>, put: &str) {
  let Some(input) = tree.text_input_snapshot() else {
    return;
  };
  // A line break at the end is the Return key, with the letters before it when they came in the same turn. An app
  // may take it for something else, sending a message say. Several lines are a paste.
  let (put, enter) = match put.strip_suffix('\n') {
    Some(line) if !line.contains('\n') => (line, true),
    _ => (put, false),
  };
  let selected = range == input.selection;
  if put.is_empty() {
    if enter {
      tree.text_input_select(range);
    } else if !range.is_empty() {
      let one_back =
        input.selection == (range.end..range.end) && previous_delete_boundary(&input.text, range.end) == range.start;
      if selected || one_back {
        tree.keyboard_delete_backward();
      } else {
        tree.text_input_replace(range, "");
      }
    }
  } else if (selected || range.is_empty()) && !put.contains('\n') {
    if !selected {
      tree.text_input_select(range);
    }
    tree.keyboard_insert(put);
  } else {
    tree.text_input_replace(range, put);
  }
  if enter {
    tree.keyboard_insert("\n");
  }
}

/// The bytes the last `units` UTF-16 units of `text` take; a character is not cut.
fn units_back(text: &str, units: usize) -> usize {
  let mut left = units;
  text
    .chars()
    .rev()
    .take_while(|letter| {
      let fits = letter.len_utf16() <= left;
      left = left.saturating_sub(letter.len_utf16());
      fits
    })
    .map(char::len_utf8)
    .sum()
}
