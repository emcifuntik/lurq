use std::sync::{
  Arc, Mutex,
  atomic::{AtomicBool, Ordering},
};

use crate::core::ElementRef;

/// Input method (IME) composition input for [`Tree::ime`](crate::app::Tree::ime),
/// the platform-neutral form of winit's `Ime` window event.
///
/// An input method composes text before it reaches the field: Japanese,
/// Chinese and Korean input, dead keys and the macOS accent menu. While a
/// composition is in progress its text (the *preedit*) is shown in the focused
/// `TextInput` at the caret, underlined, without changing the input's value;
/// [`ImeEvent::Commit`] inserts the final text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeEvent {
  /// The input method became active for the window.
  Enabled,
  /// The composition text changed. An empty `text` ends the composition
  /// without inserting anything (it was cancelled, or a commit follows).
  /// `cursor` is the input method's cursor (or selected clause) within
  /// `text`, as UTF-8 byte offsets `(start, end)`; `None` hides the caret.
  Preedit {
    text: String,
    cursor: Option<(usize, usize)>,
  },
  /// The composition finished with `text`, which the focused text input
  /// inserts like typed text (its `on_input` handlers run first).
  Commit(String),
  /// The input method was turned off for the window; any composition ends
  /// without inserting anything.
  Disabled,
}

/// Where the input method should place its candidate window: the caret of
/// the focused text input, in logical pixels from the window's top-left
/// corner. See [`Tree::ime_cursor_area`](crate::app::Tree::ime_cursor_area).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImeCursorArea {
  pub x: f32,
  pub y: f32,
  pub width: f32,
  pub height: f32,
}

/// What an input method composes into where that is no text input of lurq's: an editor the app draws itself, a page of
/// a browser, a terminal. An element that has one ([`composes_into`](crate::components::Row::composes_into)) takes
/// composed text while it has the focus, as a text input does: the window lets an input method compose, with its
/// candidate window at the caret given here.
///
/// It is told [`ImeEvent::Preedit`] and [`ImeEvent::Commit`] alone. A composition that ends with nothing, by the
/// person or because the focus left, is a preedit of no text. Keys the input method takes reach no key handler; keys it
/// does not are keys as before, so what the app does with a letter's key it goes on doing.
///
/// Made once, in the component's `create`: its clones are the same.
#[derive(Clone)]
pub struct TextComposer(Arc<Composer>);

struct Composer {
  element: ElementRef,
  caret: Mutex<ImeCursorArea>,
  composing: AtomicBool,
  told: Box<dyn Fn(ImeEvent) + Send + Sync>,
}

impl TextComposer {
  /// `element` is the ref of the element that takes the text.
  pub fn new(element: &ElementRef, told: impl Fn(ImeEvent) + Send + Sync + 'static) -> Self {
    let caret = ImeCursorArea {
      width: 1.0,
      height: 16.0,
      ..Default::default()
    };
    Self(Arc::new(Composer {
      element: element.clone(),
      caret: Mutex::new(caret),
      composing: AtomicBool::new(false),
      told: Box::new(told),
    }))
  }

  /// Where the caret is, in logical pixels from the element's top-left corner: the candidate window is placed by it, in
  /// the next turn of the window's loop.
  pub fn set_caret(&self, area: ImeCursorArea) {
    *self.0.caret.lock().unwrap() = area;
  }

  /// Whether text is composed and not committed.
  pub fn is_composing(&self) -> bool {
    self.0.composing.load(Ordering::Acquire)
  }

  pub(crate) fn id(&self) -> usize {
    Arc::as_ptr(&self.0) as *const () as usize
  }

  pub(crate) fn area(&self) -> ImeCursorArea {
    let caret = *self.0.caret.lock().unwrap();
    ImeCursorArea {
      x: self.0.element.x() + caret.x,
      y: self.0.element.y() + caret.y,
      ..caret
    }
  }

  pub(crate) fn tell(&self, event: ImeEvent) {
    match event {
      ImeEvent::Preedit { text, cursor } => {
        let was = self.0.composing.swap(!text.is_empty(), Ordering::AcqRel);
        // An input method says so before each commit too, and where nothing was composed.
        if was || !text.is_empty() {
          (self.0.told)(ImeEvent::Preedit { text, cursor });
        }
      }
      ImeEvent::Commit(text) => {
        self.0.composing.store(false, Ordering::Release);
        if !text.is_empty() {
          (self.0.told)(ImeEvent::Commit(text));
        }
      }
      ImeEvent::Enabled | ImeEvent::Disabled => self.end(),
    }
  }

  /// Ends a composition with nothing.
  pub(crate) fn end(&self) {
    self.tell(ImeEvent::Preedit {
      text: String::new(),
      cursor: None,
    });
  }
}

impl PartialEq for TextComposer {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}
