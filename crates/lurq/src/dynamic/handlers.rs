//! Event handlers a binding gives, by the handler trait a modifier takes: a function of its language called with the
//! event as a map (keys in snake case), whose answer asks what the event allows (`prevent_default: true`,
//! `stop_propagation: true`, `pass_on: true`, ..). What the generated table (`#[lurq_macros::dynamic_table]`) reads an
//! `impl IntoXxxHandler` parameter with, and the type it says it is (`types`).

#![allow(non_snake_case, non_upper_case_globals)]

use super::{Arg, DynError, DynValue};
use crate::app::events::{
  DragEvent, DropEvent, EdgePanEvent, EditEvent, FileDragEvent, FileDropEvent, HistoryEvent, HistorySwipeEvent,
  LongPressEvent, PanEvent, PinchEvent, RotateEvent, ScrollEvent, SwipeEvent, TapEvent, TextInputEvent, TouchEvent,
};

fn number(value: impl Into<f64>) -> DynValue {
  DynValue::Number(value.into())
}

fn flag(value: bool) -> DynValue {
  DynValue::Bool(value)
}

/// An enum's variant by its name in snake case: `TouchPhase::Started` is `started`.
fn name(value: &impl std::fmt::Debug) -> DynValue {
  let debug = format!("{value:?}");
  let bare = debug.split(['(', ' ', '{']).next().unwrap_or_default();
  let mut snake = String::new();
  for (index, letter) in bare.chars().enumerate() {
    if letter.is_uppercase() && index > 0 {
      snake.push('_');
    }
    snake.extend(letter.to_lowercase());
  }
  DynValue::string(snake)
}

fn text(value: Option<&str>) -> DynValue {
  value.map_or(DynValue::Null, DynValue::string)
}

macro_rules! handlers {
  ($(
    $handler:ident($event:ty) { $($key:literal : $ts:literal = |$e:ident| $value:expr),* $(,)? }
    $(answers { $($answer:literal => |$a:ident, $v:ident| $act:expr),* $(,)? })?;
  )*) => {
    /// The type of each handler: a function called with a map of these keys, each with its type in TypeScript.
    pub mod types {
      use super::super::{DynType, EventKind};
      $(pub const $handler: DynType = DynType::Handler(EventKind::Fields(&[$(($key, $ts)),*]));)*
      pub const IntoMouseEventHandler: DynType = DynType::Handler(EventKind::Mouse);
      pub const IntoKeyboardEventHandler: DynType = DynType::Handler(EventKind::Key);
      pub const IntoVoidEventHandler: DynType = DynType::Handler(EventKind::Void);
      pub const IntoPageHandler: DynType = DynType::Handler(EventKind::Fields(&[("page", "number")]));
    }

    $(
      pub fn $handler(arg: Arg) -> Result<impl crate::node::$handler, DynError> {
        let callback = arg.callback()?;
        Ok(move |event: $event| {
          let map = DynValue::map([$(($key, { let $e = &event; $value })),*]);
          let answer = callback.call(map);
          let _ = &answer;
          $($(
            {
              let $a = &event;
              if let Some($v) = answer.get($answer)
                && !matches!($v, DynValue::Null | DynValue::Bool(false))
              {
                $act;
              }
            }
          )*)?
        })
      }
    )*
  };
}

handlers! {
  IntoDragEventHandler(DragEvent) {
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
    "start_x": "number" = |e| number(e.start_x), "start_y": "number" = |e| number(e.start_y),
    "delta_x": "number" = |e| number(e.delta_x), "delta_y": "number" = |e| number(e.delta_y),
    "total_delta_x": "number" = |e| number(e.total_delta_x), "total_delta_y": "number" = |e| number(e.total_delta_y),
    "button": "string" = |e| name(&e.button), "outside_window": "boolean" = |e| flag(e.outside_window),
  };
  IntoDropEventHandler(DropEvent) {
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
    "start_x": "number" = |e| number(e.start_x), "start_y": "number" = |e| number(e.start_y),
    "total_delta_x": "number" = |e| number(e.total_delta_x), "total_delta_y": "number" = |e| number(e.total_delta_y),
    "button": "string" = |e| name(&e.button),
  };
  IntoFileDragEventHandler(FileDragEvent) {
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
    "paths": "string[]" = |e| DynValue::Array(e.paths.paths().map(|path| DynValue::string(path.to_string_lossy())).collect()),
  } answers {
    "refuse" => |event, _value| event.refuse(),
    "prevent_default" => |event, _value| event.prevent_default(),
    "stop_propagation" => |event, _value| event.stop_propagation(),
  };
  IntoFileDropEventHandler(FileDropEvent) {
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
    "paths": "string[]" = |e| DynValue::Array(e.paths.paths().map(|path| DynValue::string(path.to_string_lossy())).collect()),
  };
  IntoHistoryEventHandler(HistoryEvent) {
    "command": "string" = |e| name(&e.command()), "source": "string" = |e| name(&e.source()),
  } answers {
    "pass_on" => |event, _value| event.pass_on(),
  };
  IntoHistorySwipeEventHandler(HistorySwipeEvent) {
    "direction": "string" = |e| name(&e.direction), "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  } answers {
    "prevent_default" => |event, _value| event.prevent_default(),
    "stop_propagation" => |event, _value| event.stop_propagation(),
  };
  IntoTouchEventHandler(TouchEvent) {
    "id": "number" = |e| number(e.id as f64), "phase": "string" = |e| name(&e.phase),
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
    "force": "number | null" = |e| e.force.map_or(DynValue::Null, number),
  };
  IntoLongPressEventHandler(LongPressEvent) {
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  };
  IntoPinchEventHandler(PinchEvent) {
    "phase": "string" = |e| name(&e.phase), "scale": "number" = |e| number(e.scale),
    "delta": "number" = |e| number(e.delta), "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  };
  IntoRotateEventHandler(RotateEvent) {
    "phase": "string" = |e| name(&e.phase), "rotation": "number" = |e| number(e.rotation),
    "delta": "number" = |e| number(e.delta), "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  };
  IntoTapEventHandler(TapEvent) {
    "fingers": "number" = |e| number(e.fingers), "count": "number" = |e| number(e.count),
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  };
  IntoSwipeEventHandler(SwipeEvent) {
    "direction": "string" = |e| name(&e.direction), "fingers": "number" = |e| number(e.fingers),
    "velocity": "number" = |e| number(e.velocity), "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  };
  IntoPanEventHandler(PanEvent) {
    "phase": "string" = |e| name(&e.phase), "fingers": "number" = |e| number(e.fingers),
    "translation_x": "number" = |e| number(e.translation_x), "translation_y": "number" = |e| number(e.translation_y),
    "delta_x": "number" = |e| number(e.delta_x), "delta_y": "number" = |e| number(e.delta_y),
    "velocity_x": "number" = |e| number(e.velocity_x), "velocity_y": "number" = |e| number(e.velocity_y),
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  };
  IntoEdgePanEventHandler(EdgePanEvent) {
    "phase": "string" = |e| name(&e.phase), "edge": "string" = |e| name(&e.edge),
    "translation": "number" = |e| number(e.translation), "velocity": "number" = |e| number(e.velocity),
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
  } answers {
    "prevent_default" => |event, _value| event.prevent_default(),
  };
  IntoEditEventHandler(EditEvent) {
    "command": "string" = |e| name(&e.command()),
  } answers {
    "pass_on" => |event, _value| event.pass_on(),
  };
  IntoCopyEventHandler(crate::app::events::CopyEvent) {
    "text": "string | null" = |e| text(e.text().as_deref()), "cut": "boolean" = |e| flag(e.is_cut()),
  } answers {
    "set_text" => |event, value| if let DynValue::String(text) = value { event.set_text(text.to_string()) },
    "stop_propagation" => |event, _value| event.stop_propagation(),
  };
  IntoPasteEventHandler(crate::app::events::PasteEvent) {
    "text": "string | null" = |e| text(e.text()), "markdown": "string | null" = |e| text(e.markdown()),
    "files": "string[]" = |e| DynValue::Array(e.files().iter().map(|path| DynValue::string(path.to_string_lossy())).collect()),
  } answers {
    "prevent_default" => |event, _value| event.prevent_default(),
    "stop_propagation" => |event, _value| event.stop_propagation(),
  };
  IntoScrollEventHandler(ScrollEvent) {
    "x": "number" = |e| number(e.x), "y": "number" = |e| number(e.y),
    "delta_x": "number" = |e| number(e.delta_x), "delta_y": "number" = |e| number(e.delta_y),
    "phase": "string" = |e| name(&e.phase), "source": "string" = |e| name(&e.source),
    "shift": "boolean" = |e| flag(e.shift), "ctrl": "boolean" = |e| flag(e.ctrl),
    "alt": "boolean" = |e| flag(e.alt), "meta": "boolean" = |e| flag(e.meta), "notched": "boolean" = |e| flag(e.notched),
  } answers {
    "prevent_default" => |event, _value| event.prevent_default(),
    "stop_propagation" => |event, _value| event.stop_propagation(),
  };
  IntoTextInputEventHandler(TextInputEvent) {
    "old_value": "string" = |e| DynValue::string(e.old_value()), "new_value": "string" = |e| DynValue::string(e.new_value()),
  } answers {
    "prevent_default" => |event, _value| event.prevent_default(),
  };
}

pub fn IntoMouseEventHandler(arg: Arg) -> Result<impl crate::node::IntoMouseEventHandler, DynError> {
  Ok(super::events::on_mouse(arg.callback()?))
}

pub fn IntoKeyboardEventHandler(arg: Arg) -> Result<impl crate::node::IntoKeyboardEventHandler, DynError> {
  Ok(super::events::on_key(arg.callback()?))
}

pub fn IntoVoidEventHandler(arg: Arg) -> Result<impl crate::node::IntoVoidEventHandler, DynError> {
  Ok(super::events::on_void(arg.callback()?))
}

pub fn IntoPageHandler(arg: Arg) -> Result<impl crate::node::IntoPageHandler, DynError> {
  let callback = arg.callback()?;
  Ok(move |page: usize| {
    callback.call(DynValue::Number(page as f64));
  })
}
