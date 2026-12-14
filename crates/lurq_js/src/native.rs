//! The state methods of a component's `ctx`, in Rust: they reach the lurq `Ctx` of the component being created
//! (design/js-bindings.md §3.3). `js/internals.js` wraps them as `ctx.signal`, `ctx.memo` and the rest.

use std::{cell::Cell, collections::HashMap, ptr::null_mut, sync::Arc};

use lurq::app::ctx::Ctx as LurqCtx;
use rquickjs::{Ctx, Exception, Function, Object, Value};

use crate::{
  handles::JsRef,
  props, runtime,
  signals::{self, JsSlot, SignalKind},
};

thread_local! {
  static CREATING: Cell<*mut LurqCtx> = const { Cell::new(null_mut()) };
}

/// Runs `f` (the JS `create` of a component) with `ctx` as the lurq `Ctx` its state methods reach.
pub(crate) fn creating<R>(ctx: &mut LurqCtx, f: impl FnOnce() -> R) -> R {
  struct Restore(*mut LurqCtx);
  impl Drop for Restore {
    fn drop(&mut self) {
      CREATING.with(|creating| creating.set(self.0));
    }
  }
  let _restore = Restore(CREATING.with(|creating| creating.replace(ctx as *mut LurqCtx)));
  f()
}

/// The lurq `Ctx` of the component being created, for a state method; a JS error outside `create`.
fn with_creating<'js, R>(
  js: &Ctx<'js>,
  method: &str,
  f: impl FnOnce(&mut LurqCtx) -> rquickjs::Result<R>,
) -> rquickjs::Result<R> {
  let creating = CREATING.with(Cell::get);
  if creating.is_null() {
    return Err(Exception::throw_message(
      js,
      &format!("ctx.{method} is called in create, not in a render"),
    ));
  }
  // Safety: `CREATING` is set by `creating` only while it runs, on this thread, from the `&mut LurqCtx` it was given;
  // the state methods run inside it, and do not keep the reference.
  f(unsafe { &mut *creating })
}

/// JS a callback of lurq's calls again: an effect, a memo, a watch. Off the UI thread there is no JS to run.
fn call_back(
  handle: &JsRef,
  arguments: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<Vec<Value<'js>>>,
) -> JsSlot {
  let outcome = runtime::with(|engine, ctx| {
    let function = engine.handles.get(&ctx, handle);
    let Some(function) = function.as_function() else {
      return JsSlot::undefined();
    };
    let result = arguments(&ctx).and_then(|arguments| {
      let mut args = rquickjs::function::Args::new(ctx.clone(), arguments.len());
      args.push_args(arguments)?;
      function.call_arg::<Value>(args)
    });
    match result {
      Ok(value) => JsSlot::save(value),
      Err(error) => {
        tracing::error!(target: "lurq_js", "{}", crate::component::describe(&ctx, error));
        JsSlot::undefined()
      }
    }
  });
  outcome.unwrap_or_else(|unavailable| {
    tracing::warn!(target: "lurq_js", "a JS effect, memo or watch was not run: {unavailable}");
    JsSlot::undefined()
  })
}

/// The JS contexts a component and its ancestors provided: what `ctx.useContext(context)` reads.
#[derive(Clone, Default)]
struct JsContexts(Arc<HashMap<u64, JsSlot>>);

fn context_id(js: &Ctx<'_>, context: &Value<'_>) -> rquickjs::Result<u64> {
  context
    .as_object()
    .and_then(|object| object.get::<_, Option<f64>>("$$context").ok().flatten())
    .map(|id| id as u64)
    .ok_or_else(|| Exception::throw_type(js, "a context is made by createContext()"))
}

pub(crate) fn natives<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
  let natives = Object::new(ctx.clone())?;

  natives.set(
    "signal",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, initial: Value<'js>, as_value: bool| -> rquickjs::Result<Value<'js>> {
        let kind = with_creating(&js, "signal", |ctx| {
          Ok(if as_value {
            SignalKind::Value(ctx.signal(JsSlot::save(initial.clone())))
          } else if let Some(number) = initial.as_number() {
            SignalKind::Number(ctx.signal(number))
          } else if let Some(text) = initial.as_string() {
            SignalKind::Text(ctx.signal(text.to_string()?))
          } else if let Some(flag) = initial.as_bool() {
            SignalKind::Flag(ctx.signal(flag))
          } else {
            SignalKind::Value(ctx.signal(JsSlot::save(initial.clone())))
          })
        })?;
        signals::to_js(&js, kind)
      },
    ),
  )?;

  natives.set(
    "memo",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, compute: Function<'js>| -> rquickjs::Result<Value<'js>> {
        let handle = save(&js, compute.into_value())?;
        let memo = with_creating(&js, "memo", |ctx| {
          Ok(ctx.memo(move || call_back(&handle, |_| Ok(Vec::new()))))
        })?;
        signals::memo_to_js(&js, memo)
      },
    ),
  )?;

  natives.set(
    "effect",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, effect: Function<'js>| -> rquickjs::Result<()> {
        let handle = save(&js, effect.into_value())?;
        with_creating(&js, "onEffect", |ctx| {
          ctx.on_effect(move || {
            call_back(&handle, |_| Ok(Vec::new()));
          });
          Ok(())
        })
      },
    ),
  )?;

  natives.set(
    "watch",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, signal: Value<'js>, f: Function<'js>| -> rquickjs::Result<()> {
        let kind = signals::of(&signal).ok_or_else(|| Exception::throw_type(&js, "ctx.watch watches a signal"))?;
        let handle = save(&js, f.into_value())?;
        with_creating(&js, "watch", |ctx| {
          match kind {
            SignalKind::Number(signal) => ctx.watch(&signal, move |value: &f64| {
              let value = *value;
              call_back(&handle, move |ctx| Ok(vec![Value::new_number(ctx.clone(), value)]));
            }),
            SignalKind::Text(signal) => ctx.watch(&signal, move |value: &String| {
              let value = value.clone();
              call_back(&handle, move |ctx| {
                Ok(vec![rquickjs::String::from_str(ctx.clone(), &value)?.into_value()])
              });
            }),
            SignalKind::Flag(signal) => ctx.watch(&signal, move |value: &bool| {
              let value = *value;
              call_back(&handle, move |ctx| Ok(vec![Value::new_bool(ctx.clone(), value)]));
            }),
            SignalKind::Value(signal) => ctx.watch(&signal, move |value: &JsSlot| {
              let value = value.clone();
              call_back(&handle, move |ctx| Ok(vec![value.get(ctx)]));
            }),
          }
          Ok(())
        })
      },
    ),
  )?;

  natives.set(
    "provide",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, context: Value<'js>, value: Value<'js>| -> rquickjs::Result<()> {
        let id = context_id(&js, &context)?;
        with_creating(&js, "provide", |ctx| {
          let mut contexts = ctx.use_context::<JsContexts>().unwrap_or_default().0.as_ref().clone();
          contexts.insert(id, JsSlot::save(value));
          ctx.provide(JsContexts(Arc::new(contexts)));
          Ok(())
        })
      },
    ),
  )?;

  natives.set(
    "useContext",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, context: Value<'js>| -> rquickjs::Result<Value<'js>> {
        if let Some(name) = context.as_string() {
          let name = name.to_string()?;
          let reader = runtime::running().and_then(|engine| engine.config.contexts.get(&name).cloned());
          let Some(reader) = reader else {
            return Err(Exception::throw_reference(
              &js,
              &format!("the app gives no context named {name}"),
            ));
          };
          let prop = with_creating(&js, "useContext", |ctx| Ok(reader(ctx)))?;
          return match prop {
            Some(prop) => props::to_js(&js, &prop),
            None => Ok(Value::new_undefined(js.clone())),
          };
        }
        let id = context_id(&js, &context)?;
        let slot = with_creating(&js, "useContext", |ctx| {
          Ok(
            ctx
              .use_context::<JsContexts>()
              .and_then(|contexts| contexts.0.get(&id).cloned()),
          )
        })?;
        Ok(slot.map_or_else(|| Value::new_undefined(js.clone()), |slot| slot.get(&js)))
      },
    ),
  )?;

  natives.set(
    "elementRef",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Value<'js>> {
      let focus = with_creating(&js, "elementRef", |ctx| Ok(ctx.focus_handle()))?;
      signals::element_ref_to_js(&js, lurq::core::ElementRef::new(), focus)
    }),
  )?;

  Ok(natives)
}

fn save(js: &Ctx<'_>, value: Value<'_>) -> rquickjs::Result<JsRef> {
  runtime::running()
    .map(|engine| engine.handles.save(value))
    .ok_or_else(|| Exception::throw_internal(js, "lurq_js is not running"))
}
