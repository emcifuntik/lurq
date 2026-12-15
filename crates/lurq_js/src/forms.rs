//! lurq's forms from JS (design/js-bindings.md §19): `ctx.form({ defaults, validate, onSubmit, onInvalid })`, its
//! fields given to `<FormTextInput field={form.text("name")}>`, and `<Form form={form}>` around them.
//!
//! A value of Rust's JS carries without reading it is a `Native` object (`DynValue::Native`): a field's control, the
//! form itself.

use std::sync::Arc;

use lurq::{
  components::{FormData, FormErrors, FormHandle, FormOptions, FormValue, FormValues, ValidationResult},
  dynamic::NativeValue,
};
use rquickjs::{Class, Ctx, Function, JsLifetime, Object, Value, class::Trace};

use crate::{handles::Handle, runtime};

/// A value of Rust's, as JS carries it.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "Native")]
pub(crate) struct NativeObject {
  #[qjs(skip_trace)]
  pub(crate) value: NativeValue,
}

#[rquickjs::methods]
impl NativeObject {
  /// What it is: `"text field"`, `"form"`.
  #[qjs(get)]
  pub fn kind(&self) -> String {
    self.value.kind.to_owned()
  }
}

pub(crate) fn native_to_js<'js>(js: &Ctx<'js>, value: NativeValue) -> rquickjs::Result<Value<'js>> {
  Ok(Class::instance(js.clone(), NativeObject { value })?.into_value())
}

/// The value of Rust's a JS value carries: a `Native`, or a form, which is one.
pub(crate) fn native_of(value: &Value<'_>) -> Option<NativeValue> {
  if let Ok(native) = Class::<NativeObject>::from_value(value) {
    return Some(native.borrow().value.clone());
  }
  let form = Class::<FormObject>::from_value(value).ok()?;
  let handle = form.borrow().handle.clone();
  Some(NativeValue::new("form", handle))
}

/// A form, as JS holds it.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "Form")]
pub(crate) struct FormObject {
  #[qjs(skip_trace)]
  pub(crate) handle: FormHandle,
}

fn value_to_js<'js>(js: &Ctx<'js>, value: &FormValue) -> rquickjs::Result<Value<'js>> {
  Ok(match value {
    FormValue::String(text) => rquickjs::String::from_str(js.clone(), text)?.into_value(),
    FormValue::Number(number) => Value::new_number(js.clone(), *number),
    FormValue::Bool(flag) => Value::new_bool(js.clone(), *flag),
    FormValue::Range(start, end) => {
      let pair = rquickjs::Array::new(js.clone())?;
      pair.set(0, *start)?;
      pair.set(1, *end)?;
      pair.into_value()
    }
  })
}

fn value_of(value: &Value<'_>) -> Option<FormValue> {
  if let Some(flag) = value.as_bool() {
    return Some(FormValue::Bool(flag));
  }
  if let Some(text) = value.as_string() {
    return text.to_string().ok().map(|text| FormValue::String(text.into()));
  }
  if let Some(number) = value.as_number() {
    return Some(FormValue::Number(number));
  }
  let pair = value.as_array()?;
  let (start, end) = (pair.get::<f64>(0).ok()?, pair.get::<f64>(1).ok()?);
  Some(FormValue::Range(start, end))
}

pub(crate) fn values_to_js<'js>(js: &Ctx<'js>, values: &FormValues) -> rquickjs::Result<Object<'js>> {
  let object = Object::new(js.clone())?;
  for (name, value) in values.entries() {
    object.set(name, value_to_js(js, value)?)?;
  }
  Ok(object)
}

fn errors_to_js<'js>(js: &Ctx<'js>, errors: &FormErrors) -> rquickjs::Result<Object<'js>> {
  let object = Object::new(js.clone())?;
  for (name, messages) in errors.entries() {
    let list = rquickjs::Array::new(js.clone())?;
    for (index, message) in messages.iter().enumerate() {
      list.set(index, &**message)?;
    }
    object.set(name, list)?;
  }
  Ok(object)
}

#[rquickjs::methods]
impl FormObject {
  /// The text field `name`, for `<FormTextInput field>`.
  pub fn text<'js>(&self, js: Ctx<'js>, name: String) -> rquickjs::Result<Value<'js>> {
    native_to_js(&js, NativeValue::new("text field", self.handle.string_control(name)))
  }

  /// The number field `name`, for `<FormSliderInput field>`.
  pub fn number<'js>(&self, js: Ctx<'js>, name: String) -> rquickjs::Result<Value<'js>> {
    native_to_js(&js, NativeValue::new("number field", self.handle.number_control(name)))
  }

  /// The flag field `name`, for `<FormCheckboxInput field>`.
  pub fn flag<'js>(&self, js: Ctx<'js>, name: String) -> rquickjs::Result<Value<'js>> {
    native_to_js(&js, NativeValue::new("flag field", self.handle.bool_control(name)))
  }

  /// The range field `name`, for `<FormRangeSliderInput field>`.
  pub fn range<'js>(&self, js: Ctx<'js>, name: String) -> rquickjs::Result<Value<'js>> {
    native_to_js(&js, NativeValue::new("range field", self.handle.range_control(name)))
  }

  /// The values of its fields now.
  pub fn values<'js>(&self, js: Ctx<'js>) -> rquickjs::Result<Object<'js>> {
    values_to_js(&js, &self.handle.values())
  }

  /// The messages of each field that is not valid.
  pub fn errors<'js>(&self, js: Ctx<'js>) -> rquickjs::Result<Object<'js>> {
    errors_to_js(&js, &self.handle.errors())
  }

  #[qjs(rename = "isDirty")]
  pub fn is_dirty(&self) -> bool {
    self.handle.is_dirty()
  }

  #[qjs(rename = "isTouched")]
  pub fn is_touched(&self) -> bool {
    self.handle.is_touched()
  }

  #[qjs(rename = "isSubmitting")]
  pub fn is_submitting(&self) -> bool {
    self.handle.is_submitting()
  }

  #[qjs(rename = "setSubmitting")]
  pub fn set_submitting(&self, submitting: bool) {
    self.handle.set_submitting(submitting);
  }

  #[qjs(rename = "setError")]
  pub fn set_error(&self, name: String, message: String) {
    self.handle.set_error(name, message);
  }

  #[qjs(rename = "clearErrors")]
  pub fn clear_errors(&self) {
    self.handle.clear_errors();
  }

  /// Checks every field: whether all are valid.
  pub fn validate(&self) -> bool {
    self.handle.validate()
  }

  /// Submits it, as its submit button does: valid, its `onSubmit` is told its values; not, its `onInvalid`.
  pub fn submit(&self) {
    // The form's values now, as its inputs would submit them: a flag by being there, a range by both its ends.
    let mut data = FormData::new();
    for (name, value) in self.handle.values().entries() {
      match value {
        FormValue::String(text) => data.append(name, &**text),
        FormValue::Number(number) => data.append(name, number.to_string()),
        FormValue::Bool(true) => data.append(name, "on"),
        FormValue::Bool(false) => {}
        FormValue::Range(low, high) => {
          data.append(name, low.to_string());
          data.append(name, high.to_string());
        }
      }
    }
    self.handle.submit(data);
  }

  /// Its fields back at their defaults.
  pub fn reset(&self) {
    self.handle.reset();
  }
}

/// A JS function a form calls, with what it is given made JS's.
fn calling(
  function: Handle,
  what: &'static str,
  given: impl for<'js> Fn(&Ctx<'js>) -> rquickjs::Result<Vec<Value<'js>>> + Send + Sync + 'static,
) -> impl Fn() -> Option<String> + Send + Sync + 'static {
  move || {
    runtime::with_handle(&function, |engine, js| {
      let function = engine.handles.get(&js, &function);
      let function = function.as_function()?;
      let outcome = given(&js).and_then(|args| {
        let mut call = rquickjs::function::Args::new(js.clone(), args.len());
        call.push_args(args)?;
        function.call_arg::<Value>(call)
      });
      match outcome {
        Ok(answer) => answer.as_string().and_then(|text| text.to_string().ok()),
        Err(error) => {
          tracing::error!(target: "lurq_js", "{what} threw: {}", crate::errors::describe(&js, error));
          None
        }
      }
    })
    .ok()
    .flatten()
  }
}

/// The form `ctx.form(options)` makes: its defaults, each field's check (answering why it is not valid, or nothing),
/// and what is told its values or its errors.
pub(crate) struct Given {
  pub(crate) options: FormOptions,
  submit: Option<Handle>,
  invalid: Option<Handle>,
}

pub(crate) fn options<'js>(js: &Ctx<'js>, options: Object<'js>) -> rquickjs::Result<Given> {
  let engine = runtime::running().ok_or_else(|| rquickjs::Exception::throw_message(js, "no engine runs"))?;
  let mut built = FormOptions::new();
  if let Some(defaults) = options.get::<_, Option<Object>>("defaults")? {
    for entry in defaults.props::<String, Value>() {
      let (name, value) = entry?;
      let value = value_of(&value).ok_or_else(|| {
        rquickjs::Exception::throw_type(
          js,
          &format!("the default of {name} is a string, a number, a boolean or [from, to]"),
        )
      })?;
      built = built.field(name, value);
    }
  }
  if let Some(checks) = options.get::<_, Option<Object>>("validate")? {
    for entry in checks.props::<String, Function>() {
      let (name, check) = entry?;
      let check = engine.handles.save(check.into_value());
      let field = name.clone();
      built = built.validate(name, move |value: Option<&FormValue>, values: &FormValues| {
        let (value, values) = (value.cloned(), values.clone());
        let asked = calling(check.clone(), "a form's check", move |js| {
          let value = match &value {
            Some(value) => value_to_js(js, value)?,
            None => Value::new_undefined(js.clone()),
          };
          Ok(vec![value, values_to_js(js, &values)?.into_value()])
        });
        match asked() {
          Some(why) if !why.is_empty() => ValidationResult::Invalid(Arc::from(why)),
          _ => {
            let _ = &field;
            ValidationResult::Valid
          }
        }
      });
    }
  }
  let submit = options
    .get::<_, Option<Function>>("onSubmit")?
    .map(|submit| engine.handles.save(submit.into_value()));
  let invalid = options
    .get::<_, Option<Function>>("onInvalid")?
    .map(|invalid| engine.handles.save(invalid.into_value()));
  Ok(Given {
    options: built,
    submit,
    invalid,
  })
}

/// The form `ctx.form` made, its `onSubmit` and `onInvalid` given it, as JS holds it.
pub(crate) fn finish<'js>(js: &Ctx<'js>, mut handle: FormHandle, given: Given) -> rquickjs::Result<Value<'js>> {
  if let Some(submit) = given.submit {
    handle = handle.on_submit(move |values| {
      calling(submit.clone(), "a form's onSubmit", move |js| {
        Ok(vec![values_to_js(js, &values)?.into_value()])
      })();
    });
  }
  if let Some(invalid) = given.invalid {
    handle = handle.on_invalid(move |errors| {
      calling(invalid.clone(), "a form's onInvalid", move |js| {
        Ok(vec![errors_to_js(js, &errors)?.into_value()])
      })();
    });
  }
  Ok(Class::instance(js.clone(), FormObject { handle })?.into_value())
}
