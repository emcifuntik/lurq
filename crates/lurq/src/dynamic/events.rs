//! Events as the maps a [`DynCallback`] is called with, and what its answer asks of the event.

use super::{DynCallback, DynValue};
use crate::app::events::{KeyboardEvent, MouseButton, MouseEvent, PointerKind};

fn flag(value: bool) -> DynValue {
  DynValue::Bool(value)
}

pub(crate) fn mouse(event: &MouseEvent) -> DynValue {
  let button = match event.button {
    MouseButton::Left => "left".to_owned(),
    MouseButton::Right => "right".to_owned(),
    MouseButton::Middle => "middle".to_owned(),
    MouseButton::Back => "back".to_owned(),
    MouseButton::Forward => "forward".to_owned(),
    MouseButton::Other(number) => format!("other {number}"),
  };
  let pointer = match event.pointer_kind {
    PointerKind::Mouse => "mouse",
    PointerKind::Touch => "touch",
    PointerKind::Pen => "pen",
  };
  DynValue::map([
    ("x", DynValue::Number(event.x.into())),
    ("y", DynValue::Number(event.y.into())),
    ("button", DynValue::string(button)),
    ("shift", flag(event.shift)),
    ("ctrl", flag(event.ctrl)),
    ("alt", flag(event.alt)),
    ("meta", flag(event.meta)),
    ("from_keyboard", flag(event.from_keyboard)),
    ("pointer", DynValue::string(pointer)),
  ])
}

pub(crate) fn key(event: &KeyboardEvent) -> DynValue {
  DynValue::map([
    ("key", DynValue::string(event.key.as_str())),
    ("code", DynValue::string(event.code.as_str())),
    ("shift", flag(event.shift)),
    ("ctrl", flag(event.ctrl)),
    ("alt", flag(event.alt)),
    ("meta", flag(event.meta)),
    ("text_input_focused", flag(event.text_input_focused)),
  ])
}

/// What a handler's answer asks: (prevent the default, stop the event).
fn asked(answer: &DynValue) -> (bool, bool) {
  let yes = |key| matches!(answer.get(key), Some(DynValue::Bool(true)));
  (yes("prevent_default"), yes("stop_propagation"))
}

pub(crate) fn on_mouse(callback: DynCallback) -> impl Fn(MouseEvent) + Send + Sync + 'static {
  move |event: MouseEvent| {
    let (prevent, stop) = asked(&callback.call(mouse(&event)));
    if prevent {
      event.prevent_default();
    }
    if stop {
      event.stop_propagation();
    }
  }
}

pub(crate) fn on_key(callback: DynCallback) -> impl Fn(KeyboardEvent) + Send + Sync + 'static {
  move |event: KeyboardEvent| {
    let (prevent, stop) = asked(&callback.call(key(&event)));
    if prevent {
      event.prevent_default();
    }
    if stop {
      event.stop_propagation();
    }
  }
}

pub(crate) fn on_void(callback: DynCallback) -> impl Fn() + Send + Sync + 'static {
  move || {
    callback.call(DynValue::Null);
  }
}

pub(crate) fn on_flag(callback: DynCallback) -> impl Fn(bool) + Send + Sync + 'static {
  move |value| {
    callback.call(DynValue::Bool(value));
  }
}

pub(crate) fn on_number(callback: DynCallback) -> impl Fn(f64) + Send + Sync + 'static {
  move |value| {
    callback.call(DynValue::Number(value));
  }
}

pub(crate) fn on_text(callback: DynCallback) -> impl Fn(&str) + Send + Sync + 'static {
  move |value| {
    callback.call(DynValue::string(value));
  }
}
