//! A value of Rust's JS carries without reading it (`DynValue::Native`): a scroll state, a form's field.

use lurq::dynamic::NativeValue;
use rquickjs::{Class, Ctx, JsLifetime, Value, class::Trace};

/// A value of Rust's, as JS carries it.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "Native")]
pub(crate) struct NativeObject {
  #[qjs(skip_trace)]
  pub(crate) value: NativeValue,
}

#[rquickjs::methods]
impl NativeObject {
  /// What it is: `"scroll state"`, `"text field"`.
  #[qjs(get)]
  pub fn kind(&self) -> String {
    self.value.kind.to_owned()
  }
}

pub(crate) fn native_to_js<'js>(js: &Ctx<'js>, value: NativeValue) -> rquickjs::Result<Value<'js>> {
  Ok(Class::instance(js.clone(), NativeObject { value })?.into_value())
}

/// The value of Rust's a JS value is, where it is a `Native`.
pub(crate) fn native_of(value: &Value<'_>) -> Option<NativeValue> {
  let native = Class::<NativeObject>::from_value(value).ok()?;
  let value = native.borrow().value.clone();
  Some(value)
}
