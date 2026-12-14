//! What a Rust app gives JS (design/js-bindings.md §4.5): data copied each way ([`FromJs`], [`IntoJs`]), functions,
//! objects and classes, and the TypeScript that says what they are ([`Declarations`]).
//!
//! Data goes through [`Prop`]: JS's value is read as a `Prop` and taken from it, and a Rust value is made into one and
//! given to JS. A signal is passed as itself, not copied.

use std::{
  cell::{Ref, RefCell, RefMut},
  collections::{BTreeMap, HashMap},
  fmt,
  future::Future,
  hash::{BuildHasher, Hash},
  panic::{AssertUnwindSafe, catch_unwind},
  pin::Pin,
  sync::Arc,
  task::{Context as TaskContext, Poll},
};

use lurq::{core::Signal, dynamic::DynValue};

use crate::{JsSignal, Prop, signals::SignalKind};

/// Where a JS value did not fit what Rust takes: `note.title: expected a string, got a number`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
  path: Vec<String>,
  expected: String,
  got: String,
}

impl Mismatch {
  /// `expected` of what was `got`, a JS kind (`"a number"`) or a value.
  pub fn new(expected: impl Into<String>, got: impl Into<String>) -> Self {
    Self {
      path: Vec::new(),
      expected: expected.into(),
      got: got.into(),
    }
  }

  /// `expected`, given `value`.
  pub fn of(expected: impl Into<String>, value: &Prop) -> Self {
    Self::new(expected, kind_of(value))
  }

  /// The same mismatch, inside the field or item `at`.
  pub fn at(mut self, at: impl Into<String>) -> Self {
    self.path.insert(0, at.into());
    self
  }
}

impl fmt::Display for Mismatch {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut path = String::new();
    for part in &self.path {
      if !part.starts_with('[') && !path.is_empty() {
        path.push('.');
      }
      path.push_str(part);
    }
    if path.is_empty() {
      write!(f, "expected {}, got {}", self.expected, self.got)
    } else {
      write!(f, "{path}: expected {}, got {}", self.expected, self.got)
    }
  }
}

impl std::error::Error for Mismatch {}

/// What a JS value is, said as an error says it.
fn kind_of(value: &Prop) -> &'static str {
  match value {
    Prop::Null => "null",
    Prop::Bool(_) => "a boolean",
    Prop::Number(_) => "a number",
    Prop::String(_) => "a string",
    Prop::List(_) => "an array",
    Prop::Map(_) => "an object",
    Prop::Signal(_) => "a signal",
    Prop::Callback(_) => "a function",
  }
}

/// The TypeScript of what an app gives JS, written into `app.d.ts`: each named type once.
#[derive(Default, Debug)]
pub struct Declarations {
  types: BTreeMap<String, Option<String>>,
}

impl Declarations {
  /// Declares the type `name` with what `write` writes, unless it is declared already, and gives its name.
  pub fn declare(&mut self, name: &str, write: impl FnOnce(&mut Self) -> String) -> String {
    if !self.types.contains_key(name) {
      // Taken before it is written: a type that holds itself names itself.
      self.types.insert(name.to_owned(), None);
      let text = write(self);
      self.types.insert(name.to_owned(), Some(text));
    }
    name.to_owned()
  }

  pub(crate) fn written(&self) -> impl Iterator<Item = &str> {
    self.types.values().filter_map(Option::as_deref)
  }
}

/// A Rust value JS gives: an argument of a function the app gives, or a prop of a Rust component JS places.
/// Derived for a struct with named fields or an enum of unit variants (`#[derive(lurq_js::FromJs)]`).
pub trait FromJs: Sized {
  fn from_js(value: Prop) -> Result<Self, Mismatch>;

  /// Its TypeScript type, declaring what it names.
  fn ts(declarations: &mut Declarations) -> String {
    let _ = declarations;
    "unknown".into()
  }
}

/// A Rust value given to JS: what a function the app gives returns. `Err(text)` is thrown as an `Error` with it.
/// Derived as [`FromJs`] is.
pub trait IntoJs {
  fn into_js(self) -> Result<Prop, String>;

  /// Its TypeScript type, declaring what it names.
  fn ts(declarations: &mut Declarations) -> String {
    let _ = declarations;
    "unknown".into()
  }
}

impl FromJs for Prop {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    Ok(value)
  }
}

impl IntoJs for Prop {
  fn into_js(self) -> Result<Prop, String> {
    Ok(self)
  }
}

impl FromJs for () {
  fn from_js(_: Prop) -> Result<Self, Mismatch> {
    Ok(())
  }

  fn ts(_: &mut Declarations) -> String {
    "void".into()
  }
}

impl IntoJs for () {
  fn into_js(self) -> Result<Prop, String> {
    Ok(Prop::Null)
  }

  fn ts(_: &mut Declarations) -> String {
    "void".into()
  }
}

impl FromJs for bool {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    match value {
      Prop::Bool(value) => Ok(value),
      other => Err(Mismatch::of("a boolean", &other)),
    }
  }

  fn ts(_: &mut Declarations) -> String {
    "boolean".into()
  }
}

impl IntoJs for bool {
  fn into_js(self) -> Result<Prop, String> {
    Ok(Prop::Bool(self))
  }

  fn ts(_: &mut Declarations) -> String {
    "boolean".into()
  }
}

fn number(value: Prop) -> Result<f64, Mismatch> {
  match value {
    Prop::Number(number) => Ok(number),
    other => Err(Mismatch::of("a number", &other)),
  }
}

macro_rules! floats {
  ($($float:ty),*) => {$(
    impl FromJs for $float {
      fn from_js(value: Prop) -> Result<Self, Mismatch> {
        number(value).map(|number| number as $float)
      }

      fn ts(_: &mut Declarations) -> String {
        "number".into()
      }
    }

    impl IntoJs for $float {
      fn into_js(self) -> Result<Prop, String> {
        Ok(Prop::Number(self as f64))
      }

      fn ts(_: &mut Declarations) -> String {
        "number".into()
      }
    }
  )*};
}

floats!(f64, f32);

macro_rules! integers {
  ($($integer:ty),*) => {$(
    impl FromJs for $integer {
      fn from_js(value: Prop) -> Result<Self, Mismatch> {
        let number = number(value)?;
        if number.fract() != 0.0 || number < <$integer>::MIN as f64 || number > <$integer>::MAX as f64 {
          return Err(Mismatch::new(concat!("an integer that fits ", stringify!($integer)), number.to_string()));
        }
        Ok(number as $integer)
      }

      fn ts(_: &mut Declarations) -> String {
        "number".into()
      }
    }

    impl IntoJs for $integer {
      fn into_js(self) -> Result<Prop, String> {
        Ok(Prop::Number(self as f64))
      }

      fn ts(_: &mut Declarations) -> String {
        "number".into()
      }
    }
  )*};
}

integers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl FromJs for String {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    match value {
      Prop::String(text) => Ok(text.to_string()),
      other => Err(Mismatch::of("a string", &other)),
    }
  }

  fn ts(_: &mut Declarations) -> String {
    "string".into()
  }
}

impl IntoJs for String {
  fn into_js(self) -> Result<Prop, String> {
    Ok(Prop::String(self.into()))
  }

  fn ts(_: &mut Declarations) -> String {
    "string".into()
  }
}

impl IntoJs for &str {
  fn into_js(self) -> Result<Prop, String> {
    Ok(Prop::String(self.into()))
  }

  fn ts(_: &mut Declarations) -> String {
    "string".into()
  }
}

impl FromJs for Arc<str> {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    match value {
      Prop::String(text) => Ok(text),
      other => Err(Mismatch::of("a string", &other)),
    }
  }

  fn ts(_: &mut Declarations) -> String {
    "string".into()
  }
}

impl IntoJs for Arc<str> {
  fn into_js(self) -> Result<Prop, String> {
    Ok(Prop::String(self))
  }

  fn ts(_: &mut Declarations) -> String {
    "string".into()
  }
}

/// `ty | null`, a function type parenthesized.
fn nullable(ty: String) -> String {
  if ty.contains("=>") {
    format!("({ty}) | null")
  } else {
    format!("{ty} | null")
  }
}

impl<T: FromJs> FromJs for Option<T> {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    match value {
      Prop::Null => Ok(None),
      value => T::from_js(value).map(Some),
    }
  }

  fn ts(declarations: &mut Declarations) -> String {
    nullable(T::ts(declarations))
  }
}

impl<T: IntoJs> IntoJs for Option<T> {
  fn into_js(self) -> Result<Prop, String> {
    self.map_or(Ok(Prop::Null), IntoJs::into_js)
  }

  fn ts(declarations: &mut Declarations) -> String {
    nullable(T::ts(declarations))
  }
}

/// An array type of `item`, parenthesized where it has to be.
fn array_of(item: String) -> String {
  if item.contains(' ') {
    format!("({item})[]")
  } else {
    format!("{item}[]")
  }
}

impl<T: FromJs> FromJs for Vec<T> {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    match value {
      Prop::List(items) => items
        .into_iter()
        .enumerate()
        .map(|(index, item)| T::from_js(item).map_err(|mismatch| mismatch.at(format!("[{index}]"))))
        .collect(),
      other => Err(Mismatch::of("an array", &other)),
    }
  }

  fn ts(declarations: &mut Declarations) -> String {
    array_of(T::ts(declarations))
  }
}

impl<T: IntoJs> IntoJs for Vec<T> {
  fn into_js(self) -> Result<Prop, String> {
    self
      .into_iter()
      .map(IntoJs::into_js)
      .collect::<Result<_, _>>()
      .map(Prop::List)
  }

  fn ts(declarations: &mut Declarations) -> String {
    array_of(T::ts(declarations))
  }
}

fn entries<T: FromJs>(value: Prop) -> Result<Vec<(String, T)>, Mismatch> {
  match value {
    Prop::Map(entries) => entries
      .into_iter()
      .map(|(key, value)| {
        T::from_js(value)
          .map(|value| (key.to_string(), value))
          .map_err(|mismatch| mismatch.at(key.to_string()))
      })
      .collect(),
    other => Err(Mismatch::of("an object", &other)),
  }
}

impl<T: FromJs, S: BuildHasher + Default> FromJs for HashMap<String, T, S> {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    entries(value).map(|entries| entries.into_iter().collect())
  }

  fn ts(declarations: &mut Declarations) -> String {
    format!("Record<string, {}>", T::ts(declarations))
  }
}

impl<K: Into<Arc<str>> + Eq + Hash, T: IntoJs, S> IntoJs for HashMap<K, T, S> {
  fn into_js(self) -> Result<Prop, String> {
    self
      .into_iter()
      .map(|(key, value)| value.into_js().map(|value| (key.into(), value)))
      .collect::<Result<_, _>>()
      .map(Prop::Map)
  }

  fn ts(declarations: &mut Declarations) -> String {
    format!("Record<string, {}>", T::ts(declarations))
  }
}

impl<T: FromJs> FromJs for BTreeMap<String, T> {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    entries(value).map(|entries| entries.into_iter().collect())
  }

  fn ts(declarations: &mut Declarations) -> String {
    format!("Record<string, {}>", T::ts(declarations))
  }
}

impl<K: Into<Arc<str>>, T: IntoJs> IntoJs for BTreeMap<K, T> {
  fn into_js(self) -> Result<Prop, String> {
    self
      .into_iter()
      .map(|(key, value)| value.into_js().map(|value| (key.into(), value)))
      .collect::<Result<_, _>>()
      .map(Prop::Map)
  }

  fn ts(declarations: &mut Declarations) -> String {
    format!("Record<string, {}>", T::ts(declarations))
  }
}

macro_rules! tuples {
  ($(($($name:ident $index:tt),+)),*) => {$(
    impl<$($name: FromJs),+> FromJs for ($($name,)+) {
      fn from_js(value: Prop) -> Result<Self, Mismatch> {
        let Prop::List(items) = value else {
          return Err(Mismatch::of("an array", &value));
        };
        let mut items = items.into_iter();
        Ok(($(
          $name::from_js(items.next().unwrap_or(Prop::Null)).map_err(|mismatch| mismatch.at(format!("[{}]", $index)))?,
        )+))
      }

      fn ts(declarations: &mut Declarations) -> String {
        format!("[{}]", [$($name::ts(declarations)),+].join(", "))
      }
    }

    impl<$($name: IntoJs),+> IntoJs for ($($name,)+) {
      fn into_js(self) -> Result<Prop, String> {
        Ok(Prop::List(vec![$(self.$index.into_js()?),+]))
      }

      fn ts(declarations: &mut Declarations) -> String {
        format!("[{}]", [$($name::ts(declarations)),+].join(", "))
      }
    }
  )*};
}

tuples!((A 0, B 1), (A 0, B 1, C 2), (A 0, B 1, C 2, D 3));

impl<T: IntoJs, E: fmt::Display> IntoJs for Result<T, E> {
  fn into_js(self) -> Result<Prop, String> {
    self.map_err(|error| error.to_string()).and_then(IntoJs::into_js)
  }

  fn ts(declarations: &mut Declarations) -> String {
    T::ts(declarations)
  }
}

macro_rules! signals {
  ($($value:ty => $kind:ident, $ts:literal);*) => {$(
    impl FromJs for Signal<$value> {
      fn from_js(value: Prop) -> Result<Self, Mismatch> {
        match value {
          Prop::Signal(JsSignal(SignalKind::$kind(signal))) => Ok(signal),
          other => Err(Mismatch::of(concat!("a signal of ", $ts), &other)),
        }
      }

      fn ts(_: &mut Declarations) -> String {
        concat!("Signal<", $ts, ">").into()
      }
    }

    impl IntoJs for Signal<$value> {
      fn into_js(self) -> Result<Prop, String> {
        Ok(Prop::Signal(self.into()))
      }

      fn ts(_: &mut Declarations) -> String {
        concat!("Signal<", $ts, ">").into()
      }
    }
  )*};
}

signals!(f64 => Number, "number"; String => Text, "string"; bool => Flag, "boolean");

impl FromJs for JsSignal {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    match value {
      Prop::Signal(signal) => Ok(signal),
      other => Err(Mismatch::of("a signal", &other)),
    }
  }

  fn ts(_: &mut Declarations) -> String {
    "Signal<unknown>".into()
  }
}

impl IntoJs for JsSignal {
  fn into_js(self) -> Result<Prop, String> {
    Ok(Prop::Signal(self))
  }

  fn ts(_: &mut Declarations) -> String {
    "Signal<unknown>".into()
  }
}

impl FromJs for crate::Callback {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    match value {
      Prop::Callback(callback) => Ok(callback),
      other => Err(Mismatch::of("a function", &other)),
    }
  }

  fn ts(_: &mut Declarations) -> String {
    "(value?: unknown) => unknown".into()
  }
}

impl FromJs for DynValue {
  fn from_js(value: Prop) -> Result<Self, Mismatch> {
    Ok(crate::props::to_dyn_value(value))
  }
}

/// A Rust type JS makes instances of with `new`: `#[lurq_js::class]` on the struct, `#[lurq_js::methods]` with a
/// `#[constructor]` on its methods, and `Runtime::class::<T>("Name")`.
pub trait JsClass: JsMethods {}

/// The methods JS calls on a Rust value: written by `#[lurq_js::methods]`.
pub trait JsMethods: Sized + 'static {
  #[doc(hidden)]
  fn members() -> Vec<__private::Member<Self>>;

  #[doc(hidden)]
  fn constructor() -> Option<__private::Constructor<Self>> {
    None
  }

  #[doc(hidden)]
  fn ts_members(declarations: &mut Declarations) -> Vec<String>;
}

/// What a call into Rust from JS throws: a `TypeError` for an argument that does not fit, an `Error` otherwise.
#[doc(hidden)]
#[derive(Debug)]
pub enum Thrown {
  Type(String),
  Error(String),
}

/// What a Rust function JS called gives back: now, or later as a promise.
#[doc(hidden)]
pub enum Reply {
  Now(Result<Prop, String>),
  Later(Pin<Box<dyn Future<Output = Result<Prop, String>>>>),
}

/// A future that turns a panic while it is polled into an error.
struct CatchPanic<F>(Pin<Box<F>>);

impl<F: Future<Output = Result<Prop, String>>> Future for CatchPanic<F> {
  type Output = Result<Prop, String>;

  fn poll(mut self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<Self::Output> {
    let inner = self.0.as_mut();
    match catch_unwind(AssertUnwindSafe(|| inner.poll(cx))) {
      Ok(poll) => poll,
      Err(panic) => Poll::Ready(Err(format!("panicked: {}", panic_text(&*panic)))),
    }
  }
}

pub(crate) fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
  panic
    .downcast_ref::<&str>()
    .map(|text| (*text).to_owned())
    .or_else(|| panic.downcast_ref::<String>().cloned())
    .unwrap_or_else(|| "a panic".into())
}

/// The types a function JS calls is made of: what the call takes and what it gives. Written for closures and
/// functions of up to six arguments, each [`FromJs`], returning an [`IntoJs`] or a future of one.
pub trait JsFunction<Args>: 'static {
  #[doc(hidden)]
  fn call(&self, arguments: Vec<Prop>) -> Result<Reply, Thrown>;

  #[doc(hidden)]
  fn ts(declarations: &mut Declarations) -> (Vec<String>, String);
}

/// What a function returns, now or as a future.
#[doc(hidden)]
pub trait IntoReply<Marker> {
  fn into_reply(self) -> Reply;
  fn ts(declarations: &mut Declarations) -> String;
}

#[doc(hidden)]
pub struct Now;
#[doc(hidden)]
pub struct Later;

impl<T: IntoJs> IntoReply<Now> for T {
  fn into_reply(self) -> Reply {
    Reply::Now(self.into_js())
  }

  fn ts(declarations: &mut Declarations) -> String {
    <T as IntoJs>::ts(declarations)
  }
}

impl<F> IntoReply<Later> for F
where
  F: Future + 'static,
  F::Output: IntoJs,
{
  fn into_reply(self) -> Reply {
    Reply::Later(Box::pin(CatchPanic(Box::pin(async move { self.await.into_js() }))))
  }

  fn ts(declarations: &mut Declarations) -> String {
    format!("Promise<{}>", <F::Output as IntoJs>::ts(declarations))
  }
}

macro_rules! functions {
  ($(($($arg:ident),*)),*) => {$(
    #[allow(non_snake_case, unused_mut, unused_variables)]
    impl<Fun, Ret, Marker, $($arg),*> JsFunction<(Marker, $($arg,)*)> for Fun
    where
      Fun: Fn($($arg),*) -> Ret + 'static,
      Ret: IntoReply<Marker>,
      $($arg: FromJs,)*
    {
      fn call(&self, arguments: Vec<Prop>) -> Result<Reply, Thrown> {
        let mut arguments = arguments.into_iter();
        let mut index = 0;
        $(
          index += 1;
          let $arg = $arg::from_js(arguments.next().unwrap_or(Prop::Null))
            .map_err(|mismatch| Thrown::Type(format!("argument {index}: {mismatch}")))?;
        )*
        Ok((self)($($arg),*).into_reply())
      }

      fn ts(declarations: &mut Declarations) -> (Vec<String>, String) {
        let mut index = 0;
        let parameters = vec![$({
          index += 1;
          format!("arg{index}: {}", $arg::ts(declarations))
        }),*];
        (parameters, Ret::ts(declarations))
      }
    }
  )*};
}

functions!(
  (),
  (A),
  (A, B),
  (A, B, C),
  (A, B, C, D),
  (A, B, C, D, E),
  (A, B, C, D, E, F)
);

/// What the macros of `lurq_js_macros` call. Not for an app.
#[doc(hidden)]
pub mod __private {
  use super::*;

  pub type Constructor<T> = fn(Vec<Prop>) -> Result<T, Thrown>;

  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum MemberKind {
    Method,
    Getter,
    Setter,
    Static,
  }

  pub struct Member<T> {
    pub name: &'static str,
    pub kind: MemberKind,
    #[allow(clippy::type_complexity)]
    pub call: fn(Option<&RefCell<T>>, Vec<Prop>) -> Result<Reply, Thrown>,
  }

  /// The fields of an object JS gave, for a derived struct to take by name.
  pub struct Fields(Vec<(Arc<str>, Prop)>);

  pub fn fields(value: Prop, name: &str) -> Result<Fields, Mismatch> {
    match value {
      Prop::Map(entries) => Ok(Fields(entries)),
      other => Err(Mismatch::of(format!("an object ({name})"), &other)),
    }
  }

  /// The field `key`, taken; a missing one is `null`, which an `Option` takes.
  pub fn field<T: FromJs>(fields: &mut Fields, key: &str) -> Result<T, Mismatch> {
    let value = fields
      .0
      .iter()
      .position(|(given, _)| given.as_ref() == key)
      .map_or(Prop::Null, |at| fields.0.swap_remove(at).1);
    T::from_js(value).map_err(|mismatch| mismatch.at(key))
  }

  pub fn text(value: Prop, expected: &str) -> Result<Arc<str>, Mismatch> {
    match value {
      Prop::String(text) => Ok(text),
      other => Err(Mismatch::of(expected, &other)),
    }
  }

  pub fn arg<T: FromJs>(arguments: &mut std::vec::IntoIter<Prop>, name: &str) -> Result<T, Thrown> {
    T::from_js(arguments.next().unwrap_or(Prop::Null)).map_err(|mismatch| Thrown::Type(format!("{name}: {mismatch}")))
  }

  pub fn this<T>(this: Option<&RefCell<T>>) -> Result<&RefCell<T>, Thrown> {
    this.ok_or_else(|| Thrown::Type("called on nothing".into()))
  }

  const IN_USE: &str = "the value is in use: a call into it called it again";

  pub fn borrow<T>(this: &RefCell<T>) -> Result<Ref<'_, T>, Thrown> {
    this.try_borrow().map_err(|_| Thrown::Error(IN_USE.into()))
  }

  pub fn borrow_mut<T>(this: &RefCell<T>) -> Result<RefMut<'_, T>, Thrown> {
    this.try_borrow_mut().map_err(|_| Thrown::Error(IN_USE.into()))
  }

  /// An async method is given a clone of the value: it cannot hold a borrow of what JS keeps across an `await`. A
  /// type with async methods derives `Clone` and keeps what it shares in an `Arc`.
  pub fn clone_for_async<T: Clone>(this: &RefCell<T>) -> Result<T, Thrown> {
    borrow(this).map(|this| this.clone())
  }

  pub fn reply<M, R: IntoReply<M>>(value: R) -> Result<Reply, Thrown> {
    Ok(value.into_reply())
  }

  pub fn later<F>(future: F) -> Result<Reply, Thrown>
  where
    F: Future + 'static,
    F::Output: IntoJs,
  {
    Ok(future.into_reply())
  }

  /// What a `#[constructor]` returns: the value, or a `Result` of it.
  pub trait Instance<T> {
    fn instance(self) -> Result<T, Thrown>;
  }

  impl<T> Instance<T> for T {
    fn instance(self) -> Result<T, Thrown> {
      Ok(self)
    }
  }

  impl<T, E: fmt::Display> Instance<T> for Result<T, E> {
    fn instance(self) -> Result<T, Thrown> {
      self.map_err(|error| Thrown::Error(error.to_string()))
    }
  }

  pub fn instance<T, I: Instance<T>>(made: I) -> Result<T, Thrown> {
    made.instance()
  }
}
