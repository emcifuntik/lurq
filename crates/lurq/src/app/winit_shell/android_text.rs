//! Text input on Android: the focused text input as the keyboard sees it.
//!
//! `GameActivity` keeps an editor of its own on Android's main thread, which the keyboard types into, and tells its
//! whole text after each change. [`EditorSync`] keeps that text and the focused input's the same; here is the way to
//! the editor, and the keyboard with what it is told about the input.
//!
//! A word being composed is part of the text, as in Android's own editors: the keyboard composes every word of
//! Latin or Cyrillic too, and the app must see it before it is confirmed.
//!
//! The editor counts in UTF-16 units, the tree in bytes of UTF-8.

use std::{
  cell::Cell,
  sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
  },
};

use winit::{
  event::TouchPhase,
  platform::android::activity::{
    AndroidApp,
    input::{ImeOptions, InputType, TextInputAction, TextInputState, TextSpan},
  },
};

use super::editor_sync::{Editor, EditorSync, EditorText};
use crate::{
  app::{
    Tree,
    runtime::{KeyboardTraits, finger::TAP_SLOP},
    window::WindowWaker,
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
  editor: Option<GameEditor>,
  sync: EditorSync,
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
    let editor = self
      .editor
      .get_or_insert_with(|| GameEditor::new(app, tree.window().loop_waker()));
    let target = tree
      .keyboard_traits()
      .zip(tree.text_input_identity())
      .map(|(traits, (id, lines))| (id, traits, lines));
    let Some(target) = target else {
      if self.target.take().is_some() {
        editor.ask(|app| app.hide_soft_input(false));
      }
      return;
    };
    let is_new = self.target != Some(target);
    if is_new {
      self.target = Some(target);
      let (_, traits, lines) = target;
      let (action, options) = action(traits.return_key, lines);
      editor.ask(|app| app.set_ime_editor_info(input_type(traits, lines), action, options));
      self.sync.start(editor, tree);
    }
    if std::mem::take(&mut self.tapped) || is_new {
      editor.ask(|app| app.show_soft_input(false));
    }
    if !is_new {
      self.sync.turn(editor, tree);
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
}

/// `GameActivity`'s editor. What it is asked for goes through a pipe to Android's main thread, which takes one of
/// it at each turn of its loop.
struct GameEditor {
  app: AndroidApp,
  /// Turns lurq's loop.
  wake: WindowWaker,
  /// How much went into the pipe so far.
  asked: Cell<u64>,
  /// How much of it Android's thread is known to have done.
  done: Arc<AtomicU64>,
  /// Which of it was the last text the editor was told.
  told: u64,
}

impl GameEditor {
  fn new(app: AndroidApp, wake: WindowWaker) -> Self {
    Self {
      app,
      wake,
      asked: Cell::new(0),
      done: Arc::default(),
      told: 0,
    }
  }

  fn ask(&self, what: impl FnOnce(&AndroidApp)) {
    what(&self.app);
    self.asked.set(self.asked.get() + 1);
  }
}

impl Editor for GameEditor {
  fn read(&self) -> Option<EditorText> {
    if self.done.load(Ordering::Acquire) < self.told {
      return None;
    }
    let TextInputState { text, selection, .. } = self.app.text_input_state();
    // A keyboard may give the selection either way.
    let selection = selection.start.min(selection.end)..selection.start.max(selection.end);
    Some(EditorText { text, selection })
  }

  fn tell(&mut self, EditorText { text, selection }: EditorText) {
    let state = TextInputState {
      text,
      selection: TextSpan {
        start: selection.start,
        end: selection.end,
      },
      compose_region: None,
    };
    self.ask(|app| app.set_text_input_state(state));
    self.told = self.asked.get();
    let (told, done, wake) = (self.told, self.done.clone(), self.wake.clone());
    // One turn more than there is in the pipe: which of the two a turn does first is not said.
    let turns = told - done.load(Ordering::Acquire) + 1;
    after_main_turns(
      self.app.clone(),
      turns,
      Box::new(move || {
        done.fetch_max(told, Ordering::Release);
        // What was typed since then was left unread.
        wake();
      }),
    );
  }
}

/// Runs `then` on Android's main thread, in the last of `turns` turns of its loop from now.
fn after_main_turns(app: AndroidApp, turns: u64, then: Box<dyn FnOnce() + Send>) {
  let next = app.clone();
  app.run_on_java_main_thread(Box::new(move || {
    if turns > 1 {
      after_main_turns(next, turns - 1, then);
    } else {
      then();
    }
  }));
}

fn input_type(traits: KeyboardTraits, lines: bool) -> InputType {
  let text = InputType::TYPE_CLASS_TEXT;
  let kind = match traits.kind {
    KeyboardKind::Number | KeyboardKind::Decimal => {
      let mut number = InputType::TYPE_CLASS_NUMBER;
      number.set(
        InputType::TYPE_NUMBER_FLAG_DECIMAL,
        traits.kind == KeyboardKind::Decimal,
      );
      number.set(InputType::TYPE_NUMBER_VARIATION_PASSWORD, traits.secure);
      number
    }
    KeyboardKind::Phone => InputType::TYPE_CLASS_PHONE,
    _ if traits.secure => text | InputType::TYPE_TEXT_VARIATION_PASSWORD,
    KeyboardKind::Email => text | InputType::TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
    KeyboardKind::Url => text | InputType::TYPE_TEXT_VARIATION_URI,
    KeyboardKind::Search | KeyboardKind::Text | KeyboardKind::None => {
      text | InputType::TYPE_TEXT_FLAG_AUTO_CORRECT | InputType::TYPE_TEXT_FLAG_CAP_SENTENCES
    }
  };
  // Without it, whatever the kind, the editor takes the line breaks out of the text.
  if lines {
    kind | InputType::TYPE_TEXT_FLAG_MULTI_LINE
  } else {
    kind
  }
}

/// What the return key says, for the editor and for the keyboard, which reads it from the options.
fn action(key: ReturnKey, lines: bool) -> (TextInputAction, ImeOptions) {
  let action = match key {
    ReturnKey::Default => TextInputAction::Unspecified,
    ReturnKey::Done => TextInputAction::Done,
    ReturnKey::Go => TextInputAction::Go,
    ReturnKey::Next => TextInputAction::Next,
    ReturnKey::Search => TextInputAction::Search,
    ReturnKey::Send => TextInputAction::Send,
  };
  let mut options = ImeOptions::IME_FLAG_NO_FULLSCREEN | ImeOptions::from_bits_retain(i32::from(action) as u32);
  // An action does not arrive, for winit drops it; a line break does, and is Enter to the app.
  options.set(ImeOptions::IME_FLAG_NO_ENTER_ACTION, lines);
  (action, options)
}
