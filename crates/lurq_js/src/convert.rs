//! JS values to lurq's dynamic values and back, and names from JS's camel case to lurq's snake case
//! (design/js-bindings.md §3.2).

use std::sync::Arc;

use lurq::dynamic::{DynCallback, DynSignal, DynType, DynValue};
use rquickjs::{Array, Ctx, Function, Object, Value};

use crate::{
  handles::Handle,
  runtime::{self, Engine},
  signals::SignalKind,
};

/// `cornerRadius` as lurq names it: `corner_radius`.
pub(crate) fn snake(name: &str) -> String {
  let mut snake = String::with_capacity(name.len() + 4);
  for character in name.chars() {
    if character.is_ascii_uppercase() {
      if !snake.is_empty() {
        snake.push('_');
      }
      snake.push(character.to_ascii_lowercase());
    } else {
      snake.push(character);
    }
  }
  snake
}

/// `text_input_focused` as JS names it: `textInputFocused`.
pub(crate) fn camel(name: &str) -> String {
  let mut camel = String::with_capacity(name.len());
  let mut upper = false;
  for character in name.chars() {
    if character == '_' {
      upper = true;
    } else if upper {
      camel.push(character.to_ascii_uppercase());
      upper = false;
    } else {
      camel.push(character);
    }
  }
  camel
}

/// A JS value as a property's value. Map keys and the values of a property that takes one of some names are renamed
/// to lurq's case (`{ cornerRadius: 4 }`, `justify="spaceBetween"`); functions become callbacks into this runtime.
pub(crate) fn to_dyn(engine: &Engine, value: &Value<'_>, ty: Option<DynType>) -> Result<DynValue, String> {
  if value.is_null() || value.is_undefined() {
    return Ok(DynValue::Null);
  }
  if let Some(flag) = value.as_bool() {
    return Ok(DynValue::Bool(flag));
  }
  if let Some(number) = value.as_number() {
    return Ok(DynValue::Number(number));
  }
  if let Some(text) = value.as_string() {
    let text = text.to_string().map_err(|error| error.to_string())?;
    return Ok(match ty {
      Some(DynType::Enum(_)) => DynValue::string(snake(&text)),
      _ => DynValue::string(text),
    });
  }
  if let Some(signal) = crate::signals::of(value) {
    return match signal {
      SignalKind::Number(signal) => Ok(DynValue::Signal(DynSignal::Number(signal))),
      SignalKind::Text(signal) => Ok(DynValue::Signal(DynSignal::Text(signal))),
      SignalKind::Flag(signal) => Ok(DynValue::Signal(DynSignal::Flag(signal))),
      SignalKind::Value(_) => Err(
        "a signal of a JS value binds no control: a control takes a signal of a number, \
                                   a string or a boolean"
          .into(),
      ),
    };
  }
  if let Some(element) = crate::signals::element_ref_of(value) {
    return Ok(DynValue::Ref(element));
  }
  if let Some(function) = value.as_function() {
    return Ok(DynValue::Callback(callback(engine, function)));
  }
  if let Some(array) = value.as_array() {
    let items = array
      .iter::<Value>()
      .map(|item| {
        item
          .map_err(|error| error.to_string())
          .and_then(|item| to_dyn(engine, &item, None))
      })
      .collect::<Result<_, _>>()?;
    return Ok(DynValue::Array(items));
  }
  if let Some(object) = value.as_object() {
    let mut entries = Vec::new();
    for key in object.keys::<String>() {
      let key = key.map_err(|error| error.to_string())?;
      let item: Value = object.get(key.as_str()).map_err(|error| error.to_string())?;
      // The names in a map that take one of some names: a border's placement, a style's cursor.
      let ty = if key == "placement" || key == "cursor" {
        Some(DynType::Enum(&[]))
      } else {
        None
      };
      entries.push((Arc::<str>::from(snake(&key)), to_dyn(engine, &item, ty)?));
    }
    return Ok(DynValue::Map(entries));
  }
  Err(format!("a value of type {} is not a property's value", value.type_of()))
}

/// A JS function as a callback lurq calls: it runs in this runtime, with the value as JS, and answers its result.
fn callback(engine: &Engine, function: &Function<'_>) -> DynCallback {
  let handle = engine.handles.save(function.clone().into_value());
  let owner = crate::owner::current();
  DynCallback::new(move |argument| crate::owner::within(owner.as_ref(), || call(&handle, owner.as_ref(), argument)))
}

fn call(handle: &Handle, owner: Option<&crate::owner::Owner>, argument: DynValue) -> DynValue {
  let outcome = runtime::with(|engine, ctx| {
    let function = engine.handles.get(&ctx, handle);
    let Some(function) = function.as_function() else {
      return DynValue::Null;
    };
    let is_event = matches!(argument, DynValue::Map(_));
    let event = match if is_event {
      event(&ctx, engine, argument)
    } else {
      from_dyn(&ctx, argument)
    } {
      Ok(event) => event,
      Err(error) => {
        tracing::error!(target: "lurq_js", "an event did not convert: {error}");
        return DynValue::Null;
      }
    };
    match function.call::<_, Value>((event.clone(),)) {
      Ok(_) if is_event => answer(&event),
      Ok(_) => DynValue::Null,
      Err(error) => {
        crate::owner::threw(owner, "a handler", &crate::errors::describe(&ctx, error));
        DynValue::Null
      }
    }
  });
  outcome.unwrap_or(DynValue::Null)
}

/// The event as a JS object: its fields in camel case, `preventDefault()` and `stopPropagation()` as a browser's.
fn event<'js>(ctx: &Ctx<'js>, engine: &Engine, value: DynValue) -> rquickjs::Result<Value<'js>> {
  let fields = from_dyn(ctx, value)?;
  let make = engine.make_event(ctx);
  make.call((fields,))
}

/// What the handler asked of the event.
fn answer(event: &Value<'_>) -> DynValue {
  let Some(event) = event.as_object() else {
    return DynValue::Null;
  };
  let flag = |key: &str| event.get::<_, Option<bool>>(key).ok().flatten().unwrap_or(false);
  DynValue::map([
    ("prevent_default", DynValue::Bool(flag("defaultPrevented"))),
    ("stop_propagation", DynValue::Bool(flag("propagationStopped"))),
  ])
}

/// A lurq value as JS: maps become objects with camel-case keys.
pub(crate) fn from_dyn<'js>(ctx: &Ctx<'js>, value: DynValue) -> rquickjs::Result<Value<'js>> {
  Ok(match value {
    DynValue::Null => Value::new_null(ctx.clone()),
    DynValue::Bool(flag) => Value::new_bool(ctx.clone(), flag),
    DynValue::Number(number) => Value::new_number(ctx.clone(), number),
    DynValue::String(text) => rquickjs::String::from_str(ctx.clone(), &text)?.into_value(),
    DynValue::Array(items) => {
      let array = Array::new(ctx.clone())?;
      for (index, item) in items.into_iter().enumerate() {
        array.set(index, from_dyn(ctx, item)?)?;
      }
      array.into_value()
    }
    DynValue::Map(entries) => {
      let object = Object::new(ctx.clone())?;
      for (key, item) in entries {
        object.set(camel(&key), from_dyn(ctx, item)?)?;
      }
      object.into_value()
    }
    DynValue::Signal(DynSignal::Number(signal)) => crate::signals::to_js(ctx, SignalKind::Number(signal))?,
    DynValue::Signal(DynSignal::Text(signal)) => crate::signals::to_js(ctx, SignalKind::Text(signal))?,
    DynValue::Signal(DynSignal::Flag(signal)) => crate::signals::to_js(ctx, SignalKind::Flag(signal))?,
    DynValue::Callback(_) | DynValue::Element(_) | DynValue::Ref(_) => Value::new_undefined(ctx.clone()),
  })
}

#[cfg(test)]
mod tests {
  use super::{camel, snake};

  #[test]
  fn names_turn_between_the_cases() {
    assert_eq!(snake("cornerRadius"), "corner_radius");
    assert_eq!(snake("onClick"), "on_click");
    assert_eq!(snake("spaceBetween"), "space_between");
    assert_eq!(snake("heading1"), "heading1");
    assert_eq!(snake("padding"), "padding");
    assert_eq!(camel("text_input_focused"), "textInputFocused");
    assert_eq!(camel("from_keyboard"), "fromKeyboard");
    assert_eq!(camel("x"), "x");
  }
}
