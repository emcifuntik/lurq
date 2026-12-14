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
