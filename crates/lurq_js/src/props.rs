//! What Rust gives a JS component: values, signals, callbacks (design/js-bindings.md §4.2).

use std::{fmt, sync::Arc};

use lurq::{core::Signal, dynamic::DynValue};
use rquickjs::{Array, Ctx, Function, Object, Value};

use crate::{
  convert::{from_dyn, to_dyn},
  runtime,
  signals::{self, JsSignal},
};

/// A prop a Rust app gives a JS component ([`Js::prop`](crate::Js::prop)): what JS gets as `props.<name>`.
#[derive(Clone, PartialEq)]
pub enum Prop {
  Null,
  Bool(bool),
  Number(f64),
  String(Arc<str>),
  List(Vec<Prop>),
  /// An object; its keys are given as they are.
  Map(Vec<(Arc<str>, Prop)>),
  /// A lurq signal JS reads and sets.
  Signal(JsSignal),
  /// A function JS calls.
  Callback(Callback),
  /// An instance of a class the app gave JS, or an object it gave: the same JS value each way.
  Instance(crate::JsInstance),
}

impl fmt::Debug for Prop {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Null => f.write_str("null"),
      Self::Bool(value) => write!(f, "{value}"),
      Self::Number(value) => write!(f, "{value}"),
      Self::String(text) => write!(f, "{text:?}"),
      Self::List(items) => f.debug_list().entries(items).finish(),
      Self::Map(entries) => f
        .debug_map()
        .entries(entries.iter().map(|(key, value)| (key, value)))
        .finish(),
      Self::Signal(signal) => write!(f, "{signal:?}"),
      Self::Callback(_) => f.write_str("function"),
      Self::Instance(instance) => write!(f, "{instance:?}"),
    }
  }
}

/// A Rust function JS calls with one value: its first argument, as a [`DynValue`] (an object's keys in lurq's snake
/// case). What it answers is what the call returns.
#[derive(Clone)]
pub struct Callback(Arc<dyn Fn(DynValue) -> DynValue + Send + Sync>);

impl Callback {
  pub fn new(f: impl Fn(DynValue) -> DynValue + Send + Sync + 'static) -> Self {
    Self(Arc::new(f))
  }

  /// Calls it with `value`: a JS function given to Rust runs on the UI thread, where JS is.
  pub fn call(&self, value: DynValue) -> DynValue {
    (self.0)(value)
  }
}

impl PartialEq for Callback {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

macro_rules! numbers {
  ($($number:ty),*) => {
    $(impl From<$number> for Prop {
      fn from(value: $number) -> Self {
        Self::Number(value as f64)
      }
    })*
  };
}

numbers!(f64, f32, i8, i16, i32, i64, u8, u16, u32, u64, usize, isize);

impl From<bool> for Prop {
  fn from(value: bool) -> Self {
    Self::Bool(value)
  }
}

impl From<&str> for Prop {
  fn from(value: &str) -> Self {
    Self::String(value.into())
  }
}

impl From<String> for Prop {
  fn from(value: String) -> Self {
    Self::String(value.into())
  }
}

impl From<Arc<str>> for Prop {
  fn from(value: Arc<str>) -> Self {
    Self::String(value)
  }
}

impl<T: Into<Prop>> From<Option<T>> for Prop {
  fn from(value: Option<T>) -> Self {
    value.map_or(Self::Null, Into::into)
  }
}

impl<T: Into<Prop>> From<Vec<T>> for Prop {
  fn from(items: Vec<T>) -> Self {
    Self::List(items.into_iter().map(Into::into).collect())
  }
}

impl From<JsSignal> for Prop {
  fn from(signal: JsSignal) -> Self {
    Self::Signal(signal)
  }
}

impl From<Signal<f64>> for Prop {
  fn from(signal: Signal<f64>) -> Self {
    Self::Signal(signal.into())
  }
}

impl From<Signal<String>> for Prop {
  fn from(signal: Signal<String>) -> Self {
    Self::Signal(signal.into())
  }
}

impl From<Signal<bool>> for Prop {
  fn from(signal: Signal<bool>) -> Self {
    Self::Signal(signal.into())
  }
}

impl From<Callback> for Prop {
  fn from(callback: Callback) -> Self {
    Self::Callback(callback)
  }
}

/// A prop as JS.
pub(crate) fn to_js<'js>(ctx: &Ctx<'js>, prop: &Prop) -> rquickjs::Result<Value<'js>> {
  Ok(match prop {
    Prop::Null => Value::new_null(ctx.clone()),
    Prop::Bool(value) => Value::new_bool(ctx.clone(), *value),
    Prop::Number(value) => Value::new_number(ctx.clone(), *value),
    Prop::String(text) => rquickjs::String::from_str(ctx.clone(), text)?.into_value(),
    Prop::List(items) => {
      let array = Array::new(ctx.clone())?;
      for (index, item) in items.iter().enumerate() {
        array.set(index, to_js(ctx, item)?)?;
      }
      array.into_value()
    }
    Prop::Map(entries) => {
      let object = Object::new(ctx.clone())?;
      for (key, item) in entries {
        object.set(key.as_ref(), to_js(ctx, item)?)?;
      }
      object.into_value()
    }
    Prop::Signal(signal) => signals::to_js(ctx, signal.0.clone())?,
    Prop::Instance(instance) => match runtime::running() {
      Some(engine) => engine.handles.get(ctx, &instance.0),
      None => Value::new_undefined(ctx.clone()),
    },
    Prop::Callback(callback) => {
      let callback = callback.clone();
      Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, argument: rquickjs::function::Opt<Value<'js>>| {
          let argument = match (argument.0, runtime::running()) {
            (Some(value), Some(engine)) => to_dyn(&engine, &value, None).unwrap_or(DynValue::Null),
            _ => DynValue::Null,
          };
          from_dyn(&ctx, (callback.0)(argument))
        },
      )?
      .into_value()
    }
  })
}

/// Props a Rust app gave, as the JS object a component gets.
pub(crate) fn object<'js>(ctx: &Ctx<'js>, props: &[(Arc<str>, Prop)]) -> rquickjs::Result<Object<'js>> {
  let object = Object::new(ctx.clone())?;
  for (name, prop) in props {
    object.set(name.as_ref(), to_js(ctx, prop)?)?;
  }
  Ok(object)
}

/// A JS value as a prop: what a function the app gives takes. Keys stay as JS wrote them; a function becomes a
/// [`Callback`] into this runtime.
pub(crate) fn from_js(engine: &runtime::Engine, value: &Value<'_>) -> Result<Prop, String> {
  if value.is_null() || value.is_undefined() {
    return Ok(Prop::Null);
  }
  if let Some(flag) = value.as_bool() {
    return Ok(Prop::Bool(flag));
  }
  if let Some(number) = value.as_number() {
    return Ok(Prop::Number(number));
  }
  if let Some(text) = value.as_string() {
    return text.to_string().map(Prop::from).map_err(|error| error.to_string());
  }
  if let Some(signal) = signals::of(value) {
    return Ok(Prop::Signal(JsSignal(signal)));
  }
  if crate::given::is_native(value) {
    return Ok(Prop::Instance(crate::JsInstance(engine.handles.save(value.clone()))));
  }
  if let Some(function) = value.as_function() {
    let handle = engine.handles.save(function.clone().into_value());
    let owner = crate::owner::current();
    return Ok(Prop::Callback(Callback::new(move |argument| {
      crate::owner::within(owner.as_ref(), || call_js(&handle, owner.as_ref(), argument))
    })));
  }
  if let Some(array) = value.as_array() {
    return array
      .iter::<Value>()
      .map(|item| {
        item
          .map_err(|error| error.to_string())
          .and_then(|item| from_js(engine, &item))
      })
      .collect::<Result<_, _>>()
      .map(Prop::List);
  }
  if let Some(object) = value.as_object() {
    let mut entries = Vec::new();
    for key in object.keys::<String>() {
      let key = key.map_err(|error| error.to_string())?;
      let item: Value = object.get(key.as_str()).map_err(|error| error.to_string())?;
      entries.push((Arc::<str>::from(key), from_js(engine, &item)?));
    }
    return Ok(Prop::Map(entries));
  }
  Err(format!("a value of type {} is not passed to Rust", value.type_of()))
}

/// Calls a JS function Rust was given, with one value, and answers what it returned.
fn call_js(handle: &crate::handles::Handle, owner: Option<&crate::owner::Owner>, argument: DynValue) -> DynValue {
  runtime::with_handle(handle, |engine, ctx| {
    let function = engine.handles.get(&ctx, handle);
    let Some(function) = function.as_function() else {
      return DynValue::Null;
    };
    let result = from_dyn(&ctx, argument).and_then(|argument| function.call::<_, Value>((argument,)));
    match result {
      Ok(value) => to_dyn(engine, &value, None).unwrap_or(DynValue::Null),
      Err(error) => {
        crate::owner::threw(owner, "a function given to Rust", &crate::errors::describe(&ctx, error));
        DynValue::Null
      }
    }
  })
  .unwrap_or(DynValue::Null)
}

/// A prop as a lurq value: signals of a number, a string or a boolean as themselves.
pub(crate) fn to_dyn_value(prop: Prop) -> DynValue {
  match prop {
    Prop::Null => DynValue::Null,
    Prop::Bool(value) => DynValue::Bool(value),
    Prop::Number(value) => DynValue::Number(value),
    Prop::String(text) => DynValue::String(text),
    Prop::List(items) => DynValue::Array(items.into_iter().map(to_dyn_value).collect()),
    Prop::Map(entries) => DynValue::Map(
      entries
        .into_iter()
        .map(|(key, value)| (key, to_dyn_value(value)))
        .collect(),
    ),
    Prop::Signal(JsSignal(signal)) => match signal {
      signals::SignalKind::Number(signal) => DynValue::Signal(lurq::dynamic::DynSignal::Number(signal)),
      signals::SignalKind::Text(signal) => DynValue::Signal(lurq::dynamic::DynSignal::Text(signal)),
      signals::SignalKind::Flag(signal) => DynValue::Signal(lurq::dynamic::DynSignal::Flag(signal)),
      signals::SignalKind::Value(_) => DynValue::Null,
    },
    Prop::Callback(callback) => DynValue::Callback(lurq::dynamic::DynCallback::new(move |value| (callback.0)(value))),
    // A Rust value lurq's elements take nothing of.
    Prop::Instance(_) => DynValue::Null,
  }
}
