//! An element that is no text input and takes composed text (`.composes_into(&composer)`): it is told what an input
//! method composes and commits while it has the focus, and the window lets one compose at its caret.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{
    App, Tree,
    events::{ImeCursorArea, ImeEvent, KeyboardEvent, MouseButton, TextComposer},
  },
  components::{Button, Column, Row, TextInput},
  core::{ElementRef, Signal},
};

use crate::support::TestSurface;

struct Fixture {
  tree: Tree,
  app: App,
  composer: TextComposer,
  told: Arc<Mutex<Vec<ImeEvent>>>,
  keys: Arc<Mutex<Vec<String>>>,
  value: Signal<String>,
}

impl Fixture {
  fn new() -> Self {
    let (told, keys) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (value, area) = (Signal::new(String::new()), ElementRef::new());
    let (into, pressed) = (told.clone(), keys.clone());
    let composer = TextComposer::new(&area, move |event| into.lock().unwrap().push(event));
    let mut tree = Tree::new();
    let page = Row::new()
      .size(200.0, 100.0)
      .ref_element(area)
      .focusable(true)
      .captures_keys(true)
      .composes_into(&composer)
      .on_key_down(move |event: KeyboardEvent| pressed.lock().unwrap().push(event.key.clone()));
    tree.set_root(
      Column::new()
        .child(Row::new().size(200.0, 40.0))
        .child(page)
        .child(TextInput::new(value.clone()).width(200.0).height(30.0))
        .child(Button::new("Other").tab_index(0)),
    );
    let mut app = App::new();
    tree.pass(&mut app, &TestSurface);
    Self {
      tree,
      app,
      composer,
      told,
      keys,
      value,
    }
  }

  fn press(&mut self, x: f32, y: f32) {
    self.tree.mouse_down(x, y, MouseButton::Left);
    self.tree.mouse_up(x, y, MouseButton::Left);
    self.tree.pass(&mut self.app, &TestSurface);
  }

  fn preedit(&mut self, text: &str) {
    self.tree.ime(ImeEvent::Preedit {
      text: text.to_owned(),
      cursor: None,
    });
  }

  fn told(&self) -> Vec<String> {
    let said = |event: ImeEvent| match event {
      ImeEvent::Preedit { text, .. } => format!("composes {text:?}"),
      ImeEvent::Commit(text) => format!("commits {text:?}"),
      other => format!("{other:?}"),
    };
    std::mem::take(&mut *self.told.lock().unwrap())
      .into_iter()
      .map(said)
      .collect()
  }
}

#[test]
fn what_is_composed_is_told_and_the_window_composes_at_its_caret() {
  let mut f = Fixture::new();
  assert!(!f.tree.ime_allowed());
  f.press(50.0, 90.0);
  assert!(f.tree.ime_allowed() && !f.tree.is_composing());
  f.composer.set_caret(ImeCursorArea {
    x: 30.0,
    y: 20.0,
    width: 1.0,
    height: 18.0,
  });
  let at = f.tree.ime_cursor_area().unwrap();
  assert_eq!((at.x, at.y, at.height), (30.0, 60.0, 18.0));

  f.tree.ime(ImeEvent::Enabled);
  f.preedit("に");
  assert!(f.tree.is_composing() && f.composer.is_composing());
  f.tree.key_down("Process".into(), "KeyN".into(), false, false, false);
  f.preedit("");
  f.tree.ime(ImeEvent::Commit("日".into()));
  assert!(!f.tree.is_composing());
  assert_eq!(f.told(), [r#"composes "に""#, r#"composes """#, r#"commits "日""#]);
  assert!(
    f.keys.lock().unwrap().is_empty(),
    "a key of the input method's was told"
  );
  f.tree.key_down("a".into(), "KeyA".into(), false, false, false);
  assert_eq!(*f.keys.lock().unwrap(), ["a"]);
}

#[test]
fn a_composition_ends_where_the_focus_leaves_and_an_input_has_its_own() {
  let mut f = Fixture::new();
  f.press(50.0, 90.0);
  f.preedit("か");
  let ours = f.tree.ime_cursor_area();
  f.press(50.0, 155.0);
  // The shell turns the input method off for the element left, and on for the input.
  f.tree.ime(ImeEvent::Disabled);
  assert_eq!(f.told(), [r#"composes "か""#, r#"composes """#]);
  assert_ne!(f.tree.ime_cursor_area(), ours);
  f.tree.ime(ImeEvent::Commit("字".into()));
  assert_eq!((f.value.get_untracked().as_str(), f.told().len()), ("字", 0));
}
