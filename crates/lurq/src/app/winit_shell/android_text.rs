//! Text input on Android: the focused text input as the keyboard sees it.
//!
//! `GameActivity` keeps an editor of its own on Android's thread, which the keyboard types into, and tells its whole
//! text after each change. [`TextInput`] holds what that editor and the tree's focused input last agreed on. When the
//! editor says something else, the part that changed is replaced in the tree; when the tree does (a handler refused
//! the edit, the app set the value, a finger moved the caret, another input took the focus), the editor is told.
//!
//! A word being composed is part of the text, as in Android's own editors: the keyboard composes every word of
//! Latin or Cyrillic too, and the app must see it before it is confirmed.
//!
//! The editor counts in UTF-16 units, the tree in bytes of UTF-8.

use winit::{
  event::TouchPhase,
  platform::android::activity::{
    AndroidApp,
    input::{ImeOptions, InputType, TextInputAction, TextInputState, TextSpan},
  },
};

use super::editor_change::{byte_of, change, utf16_of};
use crate::{
  app::{
    Tree,
    runtime::{KeyboardTraits, finger::TAP_SLOP},
  },
  node::node_kind::{KeyboardKind, ReturnKey},
};

/// The input the keyboard types into: its value's identity, what the keyboard is to be, whether it has several lines.
type Target = (usize, KeyboardTraits, bool);

/// Left, top, width and height.
type Bounds = (f32, f32, f32, f32);

#[derive(Default)]
pub(super) struct TextInput {
  target: Option<Target>,
  /// What the editor and the tree agree on.
  agreed: TextInputState,
  /// Where the finger on the window landed.
  landed: Option<(f32, f32)>,
  /// The input was tapped, which asks for the keyboard: the person may have sent it away with the Back button.
  tapped: bool,
}

impl TextInput {
  /// One turn of the shell: makes the keyboard's edits in the tree, then brings the editor to the tree's input.
  pub(super) fn sync(&mut self, tree: &mut Tree) {
    let Some(app) = super::android::app() else {
      return;
    };
    let target = tree
      .keyboard_traits()
      .zip(tree.text_input_identity())
      .map(|(traits, (id, lines))| (id, traits, lines));
    let Some(target) = target else {
      if self.target.take().is_some() {
        app.hide_soft_input(false);
      }
      return;
    };
    if self.target != Some(target) {
      self.target = Some(target);
      let (_, traits, lines) = target;
      app.set_ime_editor_info(
        input_type(traits, lines),
        action(traits.return_key),
        ImeOptions::IME_FLAG_NO_FULLSCREEN,
      );
      self.tell(&app, tree);
      self.tapped = false;
      app.show_soft_input(false);
      return;
    }
    if std::mem::take(&mut self.tapped) {
      app.show_soft_input(false);
    }
    let editor = app.text_input_state();
    if !same(&editor, &self.agreed) {
      apply(tree, &self.agreed.text, &editor);
      self.agreed = editor;
    }
    if state_of(tree).is_some_and(|state| !agrees(&state, &self.agreed)) {
      self.tell(&app, tree);
    }
  }

  /// Hears of a finger at `x` and `y`, and finds the taps on the focused input, whose place is `input`. All
  /// in logical pixels.
  pub(super) fn finger(&mut self, phase: TouchPhase, (x, y): (f32, f32), input: Option<Bounds>) {
    match phase {
      TouchPhase::Started => self.landed = Some((x, y)),
      TouchPhase::Moved => {}
      TouchPhase::Cancelled => self.landed = None,
      TouchPhase::Ended => {
        let still = |(from_x, from_y): (f32, f32)| (x - from_x).hypot(y - from_y) <= TAP_SLOP as f32;
        let inside = |(left, top, width, height)| x >= left && x <= left + width && y >= top && y <= top + height;
        self.tapped = self.landed.take().is_some_and(still) && input.is_some_and(inside);
      }
    }
  }

  fn tell(&mut self, app: &AndroidApp, tree: &Tree) {
    if let Some(state) = state_of(tree) {
      app.set_text_input_state(state.clone());
      self.agreed = state;
    }
  }
}

fn state_of(tree: &Tree) -> Option<TextInputState> {
  let snapshot = tree.text_input_snapshot()?;
  Some(TextInputState {
    selection: TextSpan {
      start: utf16_of(&snapshot.text, snapshot.selection.start),
      end: utf16_of(&snapshot.text, snapshot.selection.end),
    },
    text: snapshot.text,
    compose_region: None,
  })
}

/// The selection with its start first: a keyboard may give it either way.
fn ordered(span: TextSpan) -> (usize, usize) {
  (span.start.min(span.end), span.start.max(span.end))
}

fn agrees(one: &TextInputState, other: &TextInputState) -> bool {
  one.text == other.text && ordered(one.selection) == ordered(other.selection)
}

fn same(one: &TextInputState, other: &TextInputState) -> bool {
  agrees(one, other) && one.compose_region.map(ordered) == other.compose_region.map(ordered)
}

fn apply(tree: &mut Tree, before: &str, editor: &TextInputState) {
  if before != editor.text {
    let (range, text) = change(before, &editor.text);
    // A line break by itself is the Return key, which an app may take for something else, sending a message say.
    if text == "\n" {
      tree.text_input_select(range);
      tree.keyboard_insert(text);
      return;
    }
    tree.text_input_replace(range, text);
  }
  let (start, end) = ordered(editor.selection);
  tree.text_input_select(byte_of(&editor.text, start)..byte_of(&editor.text, end));
}

fn input_type(traits: KeyboardTraits, lines: bool) -> InputType {
  let text = InputType::TYPE_CLASS_TEXT;
  match traits.kind {
    KeyboardKind::Number => InputType::TYPE_CLASS_NUMBER,
    KeyboardKind::Decimal => InputType::TYPE_CLASS_NUMBER | InputType::TYPE_NUMBER_FLAG_DECIMAL,
    KeyboardKind::Phone => InputType::TYPE_CLASS_PHONE,
    _ if traits.secure => text | InputType::TYPE_TEXT_VARIATION_PASSWORD,
    KeyboardKind::Email => text | InputType::TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
    KeyboardKind::Url => text | InputType::TYPE_TEXT_VARIATION_URI,
    KeyboardKind::Search | KeyboardKind::Text | KeyboardKind::None => {
      let prose = text | InputType::TYPE_TEXT_FLAG_AUTO_CORRECT | InputType::TYPE_TEXT_FLAG_CAP_SENTENCES;
      if lines {
        prose | InputType::TYPE_TEXT_FLAG_MULTI_LINE
      } else {
        prose
      }
    }
  }
}

fn action(key: ReturnKey) -> TextInputAction {
  match key {
    ReturnKey::Default => TextInputAction::Unspecified,
    ReturnKey::Done => TextInputAction::Done,
    ReturnKey::Go => TextInputAction::Go,
    ReturnKey::Next => TextInputAction::Next,
    ReturnKey::Search => TextInputAction::Search,
    ReturnKey::Send => TextInputAction::Send,
  }
}
