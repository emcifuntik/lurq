//! lurq signals and memos as JS objects (design/js-bindings.md §3.3.3).
//!
//! A signal JS makes with `ctx.signal(..)` is a lurq [`Signal`]: a number is a `Signal<f64>`, a string a
//! `Signal<String>`, a boolean a `Signal<bool>`, and anything else a signal of a JS value. The first three are what
//! Rust code shares with JS ([`JsSignal`]): one signal, read and set on both sides.

use std::fmt;

use lurq::{
  app::component::{DevtoolsFormatter, DevtoolsInspectable},
  core::{Memo, Signal},
};
use rquickjs::{Class, Ctx, Exception, Function, JsLifetime, Value, class::Trace};

use crate::{handles::Handle, runtime};

/// A JS value held by Rust, compared as JS's `Object.is` compares; `undefined` holds nothing.
#[derive(Clone)]
pub(crate) struct JsSlot(Option<Handle>);

impl JsSlot {
  pub(crate) fn save(value: Value<'_>) -> Self {
    if value.is_undefined() {
      return Self(None);
    }
    Self(runtime::running().map(|engine| engine.handles.save(value)))
  }

  pub(crate) fn undefined() -> Self {
    Self(None)
  }

  pub(crate) fn get<'js>(&self, ctx: &Ctx<'js>) -> Value<'js> {
    match (&self.0, runtime::running()) {
      (Some(handle), Some(engine)) => engine.handles.get(ctx, handle),
      _ => Value::new_undefined(ctx.clone()),
    }
  }

  /// The engine its value is in, if it holds one.
  pub(crate) fn handle(&self) -> Option<&Handle> {
    self.0.as_ref()
  }
}

impl PartialEq for JsSlot {
  fn eq(&self, other: &Self) -> bool {
    match (&self.0, &other.0) {
      (None, None) => true,
      (Some(a), Some(b)) if a.id() == b.id() => true,
      (Some(a), Some(b)) if a.engine() != b.engine() => false,
      (Some(a), Some(_)) => runtime::with_handle(a, |_, ctx| same(&self.get(&ctx), &other.get(&ctx))).unwrap_or(false),
      _ => false,
    }
  }
}

/// `Object.is`.
fn same<'js>(a: &Value<'js>, b: &Value<'js>) -> bool {
  if let (Some(a), Some(b)) = (a.as_number(), b.as_number()) {
    return a.to_bits() == b.to_bits() || (a == b && a != 0.0);
  }
  if let (Some(a), Some(b)) = (a.as_string(), b.as_string()) {
    return a.to_string().ok() == b.to_string().ok();
  }
  a == b
}

impl fmt::Debug for JsSlot {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match &self.0 {
      Some(handle) => write!(f, "JsSlot({})", handle.id()),
      None => f.write_str("JsSlot(undefined)"),
    }
  }
}

impl DevtoolsInspectable for JsSlot {
  fn inspect(&self, formatter: &mut DevtoolsFormatter<'_>) {
    formatter.value("JS value", format!("{self:?}"));
  }
}

#[derive(Clone, Debug)]
pub(crate) enum SignalKind {
  Number(Signal<f64>),
  Text(Signal<String>),
  Flag(Signal<bool>),
  Value(Signal<JsSlot>),
}

impl SignalKind {
  fn id(&self) -> usize {
    match self {
      Self::Number(signal) => signal.id(),
      Self::Text(signal) => signal.id(),
      Self::Flag(signal) => signal.id(),
      Self::Value(signal) => signal.id(),
    }
  }
}

/// A lurq signal given to JS, as a component's prop ([`Js::signal`](crate::Js::signal)): JS reads and sets this same
/// signal, and a change on either side renders whoever read it.
#[derive(Clone, Debug)]
pub struct JsSignal(pub(crate) SignalKind);

impl PartialEq for JsSignal {
  fn eq(&self, other: &Self) -> bool {
    self.0.id() == other.0.id()
  }
}

impl From<Signal<f64>> for JsSignal {
  fn from(signal: Signal<f64>) -> Self {
    Self(SignalKind::Number(signal))
  }
}

impl From<Signal<String>> for JsSignal {
  fn from(signal: Signal<String>) -> Self {
    Self(SignalKind::Text(signal))
  }
}

impl From<Signal<bool>> for JsSignal {
  fn from(signal: Signal<bool>) -> Self {
    Self(SignalKind::Flag(signal))
  }
}

/// A signal, as JS holds it.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "Signal")]
pub(crate) struct SignalObject {
  #[qjs(skip_trace)]
  pub(crate) signal: SignalKind,
}

fn read<'js>(ctx: &Ctx<'js>, signal: &SignalKind, tracked: bool) -> rquickjs::Result<Value<'js>> {
  Ok(match signal {
    SignalKind::Number(signal) => {
      Value::new_number(ctx.clone(), if tracked { signal.get() } else { signal.get_untracked() })
    }
    SignalKind::Text(signal) => {
      let text = if tracked { signal.get() } else { signal.get_untracked() };
      rquickjs::String::from_str(ctx.clone(), &text)?.into_value()
    }
    SignalKind::Flag(signal) => {
      Value::new_bool(ctx.clone(), if tracked { signal.get() } else { signal.get_untracked() })
    }
    SignalKind::Value(signal) => (if tracked { signal.get() } else { signal.get_untracked() }).get(ctx),
  })
}

fn write<'js>(ctx: &Ctx<'js>, signal: &SignalKind, value: Value<'js>) -> rquickjs::Result<()> {
  let wrong = |kind: &str| Exception::throw_type(ctx, &format!("a signal of a {kind} is set to a {kind}"));
  match signal {
    SignalKind::Number(signal) => signal.set(value.as_number().ok_or_else(|| wrong("number"))?),
    SignalKind::Text(signal) => {
      let text = value.as_string().ok_or_else(|| wrong("string"))?.to_string()?;
      signal.set(text);
    }
    SignalKind::Flag(signal) => signal.set(value.as_bool().ok_or_else(|| wrong("boolean"))?),
    SignalKind::Value(signal) => signal.set(JsSlot::save(value)),
  }
  Ok(())
}

#[rquickjs::methods]
impl SignalObject {
  /// The value, and the render or effect reading it renders or runs again when it changes.
  pub fn get<'js>(&self, ctx: Ctx<'js>) -> rquickjs::Result<Value<'js>> {
    read(&ctx, &self.signal, true)
  }

  /// The value, read without being followed.
  #[qjs(rename = "getUntracked")]
  pub fn get_untracked<'js>(&self, ctx: Ctx<'js>) -> rquickjs::Result<Value<'js>> {
    read(&ctx, &self.signal, false)
  }

  pub fn set<'js>(&self, ctx: Ctx<'js>, value: Value<'js>) -> rquickjs::Result<()> {
    write(&ctx, &self.signal, value)
  }

  /// Sets what `f` returns for the value. A signal of an object may be changed in place by `f`, which then returns
  /// nothing: it is set to the same object, and its readers hear of it.
  pub fn update<'js>(&self, ctx: Ctx<'js>, f: Function<'js>) -> rquickjs::Result<()> {
    let current = read(&ctx, &self.signal, false)?;
    let next: Value = f.call((current.clone(),))?;
    let next = if next.is_undefined() && matches!(self.signal, SignalKind::Value(_)) {
      current
    } else {
      next
    };
    write(&ctx, &self.signal, next)
  }
}

/// A signal as a JS object.
pub(crate) fn to_js<'js>(ctx: &Ctx<'js>, signal: SignalKind) -> rquickjs::Result<Value<'js>> {
  Ok(Class::instance(ctx.clone(), SignalObject { signal })?.into_value())
}

/// The lurq signal a JS value is, if it is one.
pub(crate) fn of(value: &Value<'_>) -> Option<SignalKind> {
  let class = Class::<SignalObject>::from_value(value).ok()?;
  let signal = class.borrow().signal.clone();
  Some(signal)
}

/// A signal of data that follows `signal` (a JS value: a list, a map, nothing) and sets it back: what a control bound
/// to a list of keys or to nothing chosen is given. Read as `ty`, the type its prop takes.
pub(crate) fn data_mirror(
  engine: &crate::runtime::Engine,
  signal: Signal<JsSlot>,
  ty: Option<lurq::dynamic::DynType>,
) -> Signal<lurq::dynamic::DynData> {
  use lurq::dynamic::DynData;
  let id = engine.id;
  let read = move |slot: &JsSlot| -> Option<DynData> {
    runtime::with_engine(id, |engine, ctx| {
      crate::convert::to_dyn(engine, &slot.get(&ctx), ty)
        .ok()
        .and_then(|value| DynData::of(&value))
    })
    .ok()
    .flatten()
  };
  let write = move |data: &DynData| -> Option<JsSlot> {
    let data = data.clone();
    runtime::with_engine(id, |_, ctx| {
      crate::convert::from_dyn(&ctx, data.value()).ok().map(JsSlot::save)
    })
    .ok()
    .flatten()
  };
  let initial = read(&signal.get_untracked());
  lurq::dynamic::mirror(signal, "js data", read, write).unwrap_or_else(|| Signal::new(initial.unwrap_or(DynData::Null)))
}

/// A memo, as JS holds it: what `ctx.memo(f)` made.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "Memo")]
pub(crate) struct MemoObject {
  #[qjs(skip_trace)]
  pub(crate) memo: Memo<JsSlot>,
}

#[rquickjs::methods]
impl MemoObject {
  /// The value, and the render or effect reading it renders or runs again when it changes.
  pub fn get<'js>(&self, ctx: Ctx<'js>) -> Value<'js> {
    self.memo.get().get(&ctx)
  }
}

pub(crate) fn memo_to_js<'js>(ctx: &Ctx<'js>, memo: Memo<JsSlot>) -> rquickjs::Result<Value<'js>> {
  Ok(Class::instance(ctx.clone(), MemoObject { memo })?.into_value())
}

/// An element ref, as JS holds it: what `ctx.elementRef()` made, given to an element as its `ref`.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "ElementRef")]
pub(crate) struct ElementRefObject {
  #[qjs(skip_trace)]
  pub(crate) element: lurq::core::ElementRef,
  #[qjs(skip_trace)]
  focus: lurq::app::ctx::FocusHandle,
}

#[rquickjs::methods]
impl ElementRefObject {
  /// Where the element was laid out (`{ x, y, width, height }`, in logical pixels of the window), or `null` while
  /// it is not in the tree.
  pub fn bounds<'js>(&self, ctx: Ctx<'js>) -> rquickjs::Result<Value<'js>> {
    if !self.element.is_attached() {
      return Ok(Value::new_null(ctx));
    }
    let bounds = self.element.bounds();
    let object = rquickjs::Object::new(ctx)?;
    object.set("x", bounds.x)?;
    object.set("y", bounds.y)?;
    object.set("width", bounds.width)?;
    object.set("height", bounds.height)?;
    Ok(object.into_value())
  }

  /// Whether the element has the focus.
  pub fn focused(&self) -> bool {
    self.element.focused()
  }

  /// Gives the element the focus, once the render that follows is reconciled.
  pub fn focus(&self) {
    self.focus.focus(&self.element);
  }

  /// Gives the element the focus and shows it, as the keyboard's focus is shown.
  #[qjs(rename = "focusVisible")]
  pub fn focus_visible(&self) {
    self.focus.focus_visible(&self.element);
  }
}

pub(crate) fn element_ref_to_js<'js>(
  ctx: &Ctx<'js>,
  element: lurq::core::ElementRef,
  focus: lurq::app::ctx::FocusHandle,
) -> rquickjs::Result<Value<'js>> {
  Ok(Class::instance(ctx.clone(), ElementRefObject { element, focus })?.into_value())
}

/// The element ref a JS value is, if it is one.
pub(crate) fn element_ref_of(value: &Value<'_>) -> Option<lurq::core::ElementRef> {
  let class = Class::<ElementRefObject>::from_value(value).ok()?;
  let element = class.borrow().element.clone();
  Some(element)
}
