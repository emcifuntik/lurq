//! JS values to lurq's dynamic values and back, and names from JS's camel case to lurq's snake case
//! (design/js-bindings.md §3.2).

use std::sync::Arc;

use lurq::dynamic::{DynCallback, DynSignal, DynType, DynValue, EventKind};
use lurq::resources::Source;
use rquickjs::{Array, ArrayBuffer, Ctx, Function, Object, Value};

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
  // A signal's prop given a value: the value, read as the signal's.
  let ty = match ty {
    Some(DynType::Signal(inner)) => Some(*inner),
    other => other,
  };
  // A value or nothing: nothing as it is, a value read as the type's.
  if let Some(DynType::Nullable(inner)) = ty {
    if value.is_null() || value.is_undefined() {
      return Ok(DynValue::Null);
    }
    return to_dyn(engine, value, Some(*inner));
  }
  if matches!(ty, Some(DynType::Source)) {
    return source(engine, value).map(DynValue::Source);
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
  // A value of Rust's JS carries: a scroll state, a form's field, a form.
  #[cfg(feature = "form")]
  let native = crate::forms::native_of(value);
  #[cfg(not(feature = "form"))]
  let native = crate::opaque::native_of(value);
  if let Some(native) = native {
    return Ok(DynValue::Native(native));
  }
  if let Some(signal) = crate::signals::of(value) {
    return match signal {
      SignalKind::Number(signal) => Ok(DynValue::Signal(DynSignal::Number(signal))),
      SignalKind::Text(signal) => Ok(DynValue::Signal(DynSignal::Text(signal))),
      SignalKind::Flag(signal) => Ok(DynValue::Signal(DynSignal::Flag(signal))),
      // A signal of a list, a map or nothing: mirrored as data, read and set as the prop's type.
      SignalKind::Value(signal) => Ok(DynValue::Signal(DynSignal::Value(crate::signals::data_mirror(
        engine, signal, ty,
      )))),
    };
  }
  if let Some(element) = crate::signals::element_ref_of(value) {
    return Ok(DynValue::Ref(element));
  }
  if let Some(function) = value.as_function() {
    // A function called with more than one value gets them as its arguments.
    let spread = matches!(ty, Some(DynType::Handler(EventKind::Values(values))) if values.len() > 1);
    // An event (a mouse's, a key's, a component's own fields) is given as one, and answered with what its handler
    // asked of it; a value (a row, a date, a key) is given as it is, and answered with what the function returns.
    let given = match ty {
      Some(DynType::Handler(EventKind::Mouse | EventKind::Key | EventKind::Fields(_))) => Given::Event,
      Some(DynType::Handler(_)) => Given::Value,
      _ => Given::Either,
    };
    return Ok(DynValue::Callback(callback(engine, function, spread, given)));
  }
  // An element JSX described, where a property takes one, or where nothing says what is expected (what a function
  // returns: a table's cell).
  let unknown = matches!(ty, None | Some(DynType::Data));
  let marked = || {
    unknown
      && engine
        .internal(value.ctx(), "isElement")
        .call::<_, bool>((value.clone(),))
        .unwrap_or(false)
  };
  if (matches!(ty, Some(DynType::Element)) || marked()) && value.is_object() && !value.is_array() {
    let element = crate::elements::element(engine, value.ctx(), value)?;
    return Ok(DynValue::Element(Box::new(element)));
  }
  if let Some(array) = value.as_array() {
    let items = array
      .iter::<Value>()
      .enumerate()
      .map(|(index, item)| {
        let item_ty = match ty {
          Some(DynType::List(item)) => Some(*item),
          Some(DynType::Args(items)) => items.get(index).copied(),
          Some(DynType::Element) => Some(DynType::Element),
          _ => None,
        };
        item
          .map_err(|error| error.to_string())
          .and_then(|item| to_dyn(engine, &item, item_ty))
      })
      .collect::<Result<_, _>>()?;
    return Ok(DynValue::Array(items));
  }
  if let Some(object) = value.as_object() {
    let mut entries = Vec::new();
    for key in object.keys::<String>() {
      let key = key.map_err(|error| error.to_string())?;
      let item: Value = object.get(key.as_str()).map_err(|error| error.to_string())?;
      let name = snake(&key);
      // A key's type, where the map's is known: a value built from props, a struct's field.
      let item_ty = match ty {
        Some(DynType::Props(props)) => props.props().iter().find(|prop| prop.name == name).map(|prop| prop.ty),
        Some(DynType::Struct(fields)) => fields.iter().find(|(field, _)| *field == name).map(|(_, ty)| *ty),
        _ => None,
      }
      // The names in a map that take one of some names: a border's placement, a style's cursor.
      .or_else(|| (key == "placement" || key == "cursor").then_some(DynType::Enum(&[])));
      entries.push((Arc::<str>::from(name), to_dyn(engine, &item, item_ty)?));
    }
    return Ok(DynValue::Map(entries));
  }
  Err(format!("a value of type {} is not a property's value", value.type_of()))
}

const SOURCE: &str =
  "an address, a path, bytes (a Uint8Array or an ArrayBuffer), an imported file, or { url, headers }";

/// What a picture, a video or a sound is read from, as JS names it: an address; a path, from the module folder; bytes;
/// a file imported as a module (`import cat from "./cat.png"`); an address with its headers (`{ url, headers }`).
fn source(engine: &Engine, value: &Value<'_>) -> Result<Source, String> {
  if let Some(text) = value.as_string() {
    let text = text.to_string().map_err(|error| error.to_string())?;
    return Ok(if text.starts_with("http://") || text.starts_with("https://") {
      Source::url(&text)
    } else if text.is_empty() {
      return Err(format!("expected {SOURCE}, got an empty string"));
    } else {
      engine.sources.path(&text)
    });
  }
  let object = value
    .as_object()
    .ok_or_else(|| format!("expected {SOURCE}, got {}", value.type_of()))?;
  let read = |error: rquickjs::Error| error.to_string();
  let asset: rquickjs::Symbol = value.ctx().eval("Symbol.for(\"lurq.asset\")").map_err(read)?;
  if let Some(name) = object.get::<_, Option<String>>(asset).map_err(read)? {
    return engine
      .sources
      .asset(&name)
      .ok_or_else(|| format!("{name} is not found: there is no module folder and no asset of that name"));
  }
  if let Some(bytes) = bytes_of(value) {
    return Ok(Source::bytes(bytes));
  }
  if let Some(url) = object.get::<_, Option<String>>("url").map_err(read)? {
    let mut source = Source::url(&url);
    if let Some(headers) = object.get::<_, Option<Object>>("headers").map_err(read)? {
      for key in headers.keys::<String>() {
        let key = key.map_err(read)?;
        let header: String = headers.get(key.as_str()).map_err(read)?;
        source = source.header(&key, &header);
      }
    }
    return Ok(source);
  }
  Err(format!("expected {SOURCE}, got an object"))
}

/// The bytes of an `ArrayBuffer` or of a typed array's view of one.
fn bytes_of(value: &Value<'_>) -> Option<Arc<[u8]>> {
  let copy = |buffer: &ArrayBuffer<'_>, from: usize, length: Option<usize>| {
    // Safety: the bytes are copied out before any JS runs.
    let bytes = unsafe { buffer.as_bytes() }?;
    let to = length.map_or(bytes.len(), |length| from + length).min(bytes.len());
    Some(Arc::from(&bytes[from.min(to)..to]))
  };
  if let Some(buffer) = ArrayBuffer::from_value(value.clone()) {
    return copy(&buffer, 0, None);
  }
  let object = value.as_object()?;
  let buffer = ArrayBuffer::from_value(object.get::<_, Value>("buffer").ok()?)?;
  let from = object.get::<_, f64>("byteOffset").ok()? as usize;
  let length = object.get::<_, f64>("byteLength").ok()? as usize;
  copy(&buffer, from, Some(length))
}

/// A JS function as a callback lurq calls: it runs in this runtime, with the value as JS, and answers its result.
/// What a function of JS is given: an event, a value, or, untyped, an event where it is a map.
#[derive(Clone, Copy, PartialEq)]
enum Given {
  Event,
  Value,
  Either,
}

fn callback(engine: &Engine, function: &Function<'_>, spread: bool, given: Given) -> DynCallback {
  let handle = engine.handles.save(function.clone().into_value());
  let owner = crate::owner::current();
  DynCallback::new(move |argument| {
    crate::owner::within(owner.as_ref(), || {
      call(&handle, owner.as_ref(), argument, spread, given)
    })
  })
}

fn call(
  handle: &Handle,
  owner: Option<&crate::owner::Owner>,
  argument: DynValue,
  spread: bool,
  given: Given,
) -> DynValue {
  let outcome = runtime::with_handle(handle, |engine, ctx| {
    let function = engine.handles.get(&ctx, handle);
    let Some(function) = function.as_function() else {
      return DynValue::Null;
    };
    // Values a component tells, more than one: the function's arguments.
    if spread && let DynValue::Array(values) = argument {
      let arguments: Result<Vec<Value>, _> = values.into_iter().map(|value| from_dyn(&ctx, value)).collect();
      let result = arguments.and_then(|arguments| {
        let mut args = rquickjs::function::Args::new(ctx.clone(), arguments.len());
        args.push_args(arguments)?;
        function.call_arg::<Value>(args)
      });
      return match result {
        Ok(returned) => to_dyn(engine, &returned, None).unwrap_or(DynValue::Null),
        Err(error) => {
          crate::owner::threw(owner, "a handler", &crate::errors::describe(&ctx, error));
          DynValue::Null
        }
      };
    }
    let is_event = match given {
      Given::Event => true,
      Given::Value => false,
      Given::Either => matches!(argument, DynValue::Map(_)),
    };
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
      // What it answered: a formatter's text, a component's answer.
      Ok(returned) => to_dyn(engine, &returned, None).unwrap_or(DynValue::Null),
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
    // A canvas's 2D context is drawn through: an object of its methods, as a browser's.
    #[cfg(feature = "svg")]
    DynValue::Native(native) if native.get::<lurq::canvas::Context2D>().is_some() => {
      let context = native
        .get::<lurq::canvas::Context2D>()
        .cloned()
        .expect("asked just now");
      crate::canvas::context_to_js(ctx, context)?
    }
    DynValue::Native(native) => crate::opaque::native_to_js(ctx, native)?,
    // What a signal of data holds now: JS's own signals are of its values.
    DynValue::Signal(DynSignal::Value(signal)) => from_dyn(ctx, signal.get_untracked().value())?,
    DynValue::Callback(_) | DynValue::Element(_) | DynValue::Ref(_) | DynValue::Source(_) => {
      Value::new_undefined(ctx.clone())
    }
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
