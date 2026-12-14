//! The globals a JS writer expects besides `console`: the timers, `requestAnimationFrame`, and `fetch` when the crate
//! has it (design/js-bindings.md §3.6). `queueMicrotask`, `Promise` and `performance.now` are QuickJS's own.

use std::time::Duration;

use rquickjs::{Ctx, Exception, Function, Object, Value, function::Rest};

use crate::{
  handles::Handle,
  owner::{self, Owner},
  runtime,
};

fn delay(ms: Option<f64>) -> Duration {
  let ms = ms.filter(|ms| ms.is_finite() && *ms > 0.0).unwrap_or(0.0);
  Duration::from_secs_f64(ms / 1000.0)
}

fn engine(js: &Ctx<'_>) -> rquickjs::Result<std::rc::Rc<runtime::Engine>> {
  runtime::running().ok_or_else(|| Exception::throw_internal(js, "lurq_js is not running"))
}

fn timer<'js>(
  js: Ctx<'js>,
  f: Value<'js>,
  ms: Option<f64>,
  args: Rest<Value<'js>>,
  every: bool,
) -> rquickjs::Result<f64> {
  let name = if every { "setInterval" } else { "setTimeout" };
  if !f.is_function() {
    return Err(Exception::throw_type(&js, &format!("{name} takes a function")));
  }
  let engine = engine(&js)?;
  let callback = engine.handles.save(f);
  let arguments = args.0.into_iter().map(|arg| engine.handles.save(arg)).collect();
  Ok(engine.scheduler.set_timer(callback, delay(ms), every, arguments) as f64)
}

/// The globals; `fetch` to every host (`hosts` `None`), to the hosts a plugin was granted, or none.
pub(crate) fn install(ctx: &Ctx<'_>, hosts: Option<Option<Vec<String>>>) -> rquickjs::Result<()> {
  let globals = ctx.globals();
  globals.set(
    "setTimeout",
    Function::new(ctx.clone(), |js, f, ms, args| timer(js, f, ms, args, false))?.with_name("setTimeout")?,
  )?;
  globals.set(
    "setInterval",
    Function::new(ctx.clone(), |js, f, ms, args| timer(js, f, ms, args, true))?.with_name("setInterval")?,
  )?;
  for name in ["clearTimeout", "clearInterval"] {
    globals.set(
      name,
      Function::new(ctx.clone(), |js: Ctx<'_>, id: Option<f64>| -> rquickjs::Result<()> {
        if let Some(id) = id {
          engine(&js)?.scheduler.clear_timer(id as u64);
        }
        Ok(())
      })?
      .with_name(name)?,
    )?;
  }
  globals.set(
    "requestAnimationFrame",
    Function::new(ctx.clone(), |js: Ctx<'_>, f: Value<'_>| -> rquickjs::Result<f64> {
      if !f.is_function() {
        return Err(Exception::throw_type(&js, "requestAnimationFrame takes a function"));
      }
      let engine = engine(&js)?;
      let callback = engine.handles.save(f);
      Ok(engine.scheduler.request_frame(callback) as f64)
    })?
    .with_name("requestAnimationFrame")?,
  )?;
  globals.set(
    "cancelAnimationFrame",
    Function::new(ctx.clone(), |js: Ctx<'_>, id: Option<f64>| -> rquickjs::Result<()> {
      if let Some(id) = id {
        engine(&js)?.scheduler.cancel_frame(id as u64);
      }
      Ok(())
    })?
    .with_name("cancelAnimationFrame")?,
  )?;
  #[cfg(feature = "fetch")]
  match hosts {
    None => crate::fetch::install(ctx, None)?,
    Some(Some(hosts)) => crate::fetch::install(ctx, Some(hosts))?,
    Some(None) => {}
  }
  #[cfg(not(feature = "fetch"))]
  let _ = hosts;
  Ok(())
}

/// Calls a JS function JS handed over earlier (a timer's), as its owner's: what it throws goes there.
pub(crate) fn call_logged(what: &str, callback: &Handle, arguments: &[Handle], owner: Option<&Owner>) {
  let outcome = owner::within(owner, || {
    runtime::with_handle(callback, |engine, ctx| {
      let function = engine.handles.get(&ctx, callback);
      let Some(function) = function.as_function() else {
        return;
      };
      let arguments: Vec<Value> = arguments.iter().map(|arg| engine.handles.get(&ctx, arg)).collect();
      let result = (|| {
        let mut args = rquickjs::function::Args::new(ctx.clone(), arguments.len());
        args.push_args(arguments)?;
        function.call_arg::<Value>(args)
      })();
      if let Err(error) = result {
        owner::threw(owner, what, &crate::errors::describe(&ctx, error));
      }
    })
  });
  if let Err(unavailable) = outcome {
    tracing::warn!(target: "lurq_js", "{what} was not run: {unavailable}");
  }
}

/// Calls a frame's callback with the time, as `performance.now()` gives it.
pub(crate) fn call_with_now(what: &str, callback: &Handle, owner: Option<&Owner>) {
  let outcome = owner::within(owner, || {
    runtime::with_handle(callback, |engine, ctx| {
      let function = engine.handles.get(&ctx, callback);
      let Some(function) = function.as_function() else {
        return;
      };
      let now = ctx
        .globals()
        .get::<_, Object>("performance")
        .and_then(|performance| performance.get::<_, Function>("now"))
        .and_then(|now| now.call::<_, f64>(()))
        .unwrap_or(0.0);
      if let Err(error) = function.call::<_, Value>((now,)) {
        owner::threw(owner, what, &crate::errors::describe(&ctx, error));
      }
    })
  });
  if let Err(unavailable) = outcome {
    tracing::warn!(target: "lurq_js", "{what} was not run: {unavailable}");
  }
}
