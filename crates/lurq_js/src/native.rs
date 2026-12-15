//! The state methods of a component's `ctx`, in Rust: they reach the lurq `Ctx` of the component being created
//! (design/js-bindings.md §3.3). `js/internals.js` wraps them as `ctx.signal`, `ctx.memo` and the rest.

use std::{cell::Cell, collections::HashMap, ptr::null_mut, sync::Arc, time::Duration};

use lurq::app::ctx::Ctx as LurqCtx;
use rquickjs::{Ctx, Exception, Function, Object, Value};

use crate::{
  handles::Handle,
  owner::{self, Owner},
  props, runtime,
  signals::{self, JsSlot, SignalKind},
};

thread_local! {
  static CREATING: Cell<*mut LurqCtx> = const { Cell::new(null_mut()) };
  /// The lurq `Ctx` of the component rendering, while its JS render runs: what the methods that read the app's
  /// state as it is now (`ctx.t`, `ctx.breakpoint`, `ctx.routePath`) reach.
  static RENDERING: Cell<*mut LurqCtx> = const { Cell::new(null_mut()) };
}

/// Runs `f` (a JS component's render) with `ctx` as the lurq `Ctx` the reading methods reach.
pub(crate) fn rendering<R>(ctx: &mut LurqCtx, f: impl FnOnce() -> R) -> R {
  struct Restore(*mut LurqCtx);
  impl Drop for Restore {
    fn drop(&mut self) {
      RENDERING.with(|rendering| rendering.set(self.0));
    }
  }
  let _restore = Restore(RENDERING.with(|rendering| rendering.replace(ctx as *mut LurqCtx)));
  f()
}

/// The lurq `Ctx` of the component being created or rendered: a JS error elsewhere (a handler, a timer).
fn with_ctx<'js, R>(
  js: &Ctx<'js>,
  method: &str,
  f: impl FnOnce(&mut LurqCtx) -> rquickjs::Result<R>,
) -> rquickjs::Result<R> {
  let creating = CREATING.with(Cell::get);
  let current = if creating.is_null() {
    RENDERING.with(Cell::get)
  } else {
    creating
  };
  if current.is_null() {
    return Err(Exception::throw_message(
      js,
      &format!("ctx.{method} is called in create or in a render"),
    ));
  }
  // Safety: as `with_creating`: set only while `creating` or `rendering` runs, from the `&mut LurqCtx` it was given.
  f(unsafe { &mut *current })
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

/// A JS function lurq calls later, with the component it belongs to.
struct Owned {
  handle: Handle,
  owner: Option<Owner>,
}

fn owned(js: &Ctx<'_>, value: Value<'_>) -> rquickjs::Result<Owned> {
  Ok(Owned {
    handle: save(js, value)?,
    owner: owner::current(),
  })
}

/// JS a callback of lurq's calls again: an effect, a memo, a watch, a timer. Off the UI thread there is no JS to run.
fn call_back(
  owned: &Owned,
  what: &str,
  arguments: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<Vec<Value<'js>>>,
) -> JsSlot {
  let owner = owned.owner.as_ref();
  let outcome = owner::within(owner, || {
    runtime::with_handle(&owned.handle, |engine, ctx| {
      let function = engine.handles.get(&ctx, &owned.handle);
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
          owner::threw(owner, what, &crate::errors::describe(&ctx, error));
          JsSlot::undefined()
        }
      }
    })
  });
  outcome.unwrap_or_else(|unavailable| {
    tracing::warn!(target: "lurq_js", "{what} was not run: {unavailable}");
    JsSlot::undefined()
  })
}

/// What a JS component below an `ErrorBoundary` hands what it threw to: the handler `ctx.catchErrors` was given.
#[derive(Clone)]
pub(crate) struct Boundary(Handle);

impl Boundary {
  /// Hands the boundary's handler what `place` threw, as `{ message, stack, component }`. Whether it took it.
  pub(crate) fn catch(&self, place: &str, why: &str) -> bool {
    let (message, stack) = why.split_once('\n').unwrap_or((why, ""));
    runtime::with_handle(&self.0, |engine, ctx| {
      let handler = engine.handles.get(&ctx, &self.0);
      let Some(handler) = handler.as_function() else {
        return false;
      };
      let error = (|| {
        let error = Object::new(ctx.clone())?;
        error.set("message", message)?;
        error.set("stack", stack)?;
        error.set("component", place)?;
        handler.call::<_, Value>((error,))
      })();
      match error {
        Ok(_) => true,
        Err(error) => {
          let why = crate::errors::describe(&ctx, error);
          tracing::error!(target: "lurq_js", "an ErrorBoundary's handler threw: {why}");
          false
        }
      }
    })
    .unwrap_or(false)
  }
}

/// A lurq timeout or interval of a component, as JS holds it.
#[derive(Clone)]
enum Timer {
  Timeout(lurq::app::ctx::Timeout),
  Interval(lurq::app::ctx::Interval),
}

impl Timer {
  fn start(&self) {
    match self {
      Self::Timeout(timer) => timer.start(),
      Self::Interval(timer) => timer.start(),
    }
  }

  fn restart(&self) {
    match self {
      Self::Timeout(timer) => timer.restart(),
      Self::Interval(timer) => timer.restart(),
    }
  }

  fn stop(&self) {
    match self {
      Self::Timeout(timer) => timer.cancel(),
      Self::Interval(timer) => timer.stop(),
    }
  }

  fn is_active(&self) -> bool {
    match self {
      Self::Timeout(timer) => timer.is_active(),
      Self::Interval(timer) => timer.is_active(),
    }
  }
}

/// `{ start, restart, cancel, stop, isActive }` over a timer, a frame callback or anything that starts and stops.
fn controls<'js>(
  js: &Ctx<'js>,
  start: impl Fn() + Clone + 'js,
  restart: impl Fn() + 'js,
  stop: impl Fn() + Clone + 'js,
  active: impl Fn() -> bool + 'js,
) -> rquickjs::Result<Value<'js>> {
  let object = Object::new(js.clone())?;
  object.set("start", Function::new(js.clone(), start)?)?;
  object.set("restart", Function::new(js.clone(), restart)?)?;
  object.set("cancel", Function::new(js.clone(), stop.clone())?)?;
  object.set("stop", Function::new(js.clone(), stop)?)?;
  object.set("isActive", Function::new(js.clone(), active)?)?;
  Ok(object.into_value())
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
        let handle = owned(&js, compute.into_value())?;
        let memo = with_creating(&js, "memo", |ctx| {
          Ok(ctx.memo(move || call_back(&handle, "a memo", |_| Ok(Vec::new()))))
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
        let handle = owned(&js, effect.into_value())?;
        with_creating(&js, "onEffect", |ctx| {
          ctx.on_effect(move || {
            call_back(&handle, "an effect", |_| Ok(Vec::new()));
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
        let handle = owned(&js, f.into_value())?;
        with_creating(&js, "watch", |ctx| {
          match kind {
            SignalKind::Number(signal) => ctx.watch(&signal, move |value: &f64| {
              let value = *value;
              call_back(&handle, "a watch", move |ctx| {
                Ok(vec![Value::new_number(ctx.clone(), value)])
              });
            }),
            SignalKind::Text(signal) => ctx.watch(&signal, move |value: &String| {
              let value = value.clone();
              call_back(&handle, "a watch", move |ctx| {
                Ok(vec![rquickjs::String::from_str(ctx.clone(), &value)?.into_value()])
              });
            }),
            SignalKind::Flag(signal) => ctx.watch(&signal, move |value: &bool| {
              let value = *value;
              call_back(&handle, "a watch", move |ctx| {
                Ok(vec![Value::new_bool(ctx.clone(), value)])
              });
            }),
            SignalKind::Value(signal) => ctx.watch(&signal, move |value: &JsSlot| {
              let value = value.clone();
              call_back(&handle, "a watch", move |ctx| Ok(vec![value.get(ctx)]));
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
          // A plugin reads the contexts it was granted.
          let reader = runtime::running()
            .filter(|engine| {
              engine
                .plugin
                .as_ref()
                .is_none_or(|plugin| plugin.plugin.contexts.contains(&name))
            })
            .and_then(|engine| engine.config.contexts.get(&name).cloned());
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
    "timer",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, ms: f64, f: Function<'js>, repeat: bool| -> rquickjs::Result<Value<'js>> {
        let handle = owned(&js, f.into_value())?;
        let ms = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
        let duration = Duration::from_secs_f64(ms / 1000.0);
        let method = if repeat { "createInterval" } else { "createTimeout" };
        let timer = with_creating(&js, method, |ctx| {
          let run = move || {
            call_back(&handle, "a timer", |_| Ok(Vec::new()));
          };
          Ok(if repeat {
            Timer::Interval(ctx.create_interval(duration, run))
          } else {
            Timer::Timeout(ctx.create_timeout(duration, run))
          })
        })?;
        let (a, b, c, d) = (timer.clone(), timer.clone(), timer.clone(), timer);
        controls(
          &js,
          move || a.start(),
          move || b.restart(),
          move || c.stop(),
          move || d.is_active(),
        )
      },
    ),
  )?;

  natives.set(
    "frame",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, f: Function<'js>| -> rquickjs::Result<Value<'js>> {
        let handle = owned(&js, f.into_value())?;
        let frames = with_creating(&js, "onFrame", |ctx| {
          Ok(ctx.on_frame(move |frame| {
            let delta = frame.delta.as_secs_f64() * 1000.0;
            let goes_on = call_back(&handle, "a frame callback", move |ctx| {
              Ok(vec![Value::new_number(ctx.clone(), delta)])
            });
            let Some(answer) = goes_on.handle() else {
              return false;
            };
            runtime::with_handle(answer, |_, ctx| goes_on.get(&ctx).as_bool().unwrap_or(false)).unwrap_or(false)
          }))
        })?;
        let (a, b, c, d) = (frames.clone(), frames.clone(), frames.clone(), frames);
        controls(
          &js,
          move || a.start(),
          move || b.start(),
          move || c.cancel(),
          move || d.is_active(),
        )
      },
    ),
  )?;

  natives.set(
    "catchErrors",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, handler: Function<'js>| -> rquickjs::Result<()> {
        let handle = save(&js, handler.into_value())?;
        with_creating(&js, "catchErrors", |ctx| {
          ctx.provide(Boundary(handle));
          Ok(())
        })
      },
    ),
  )?;

  app_natives(ctx, &natives)?;

  natives.set(
    "elementRef",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Value<'js>> {
      let focus = with_creating(&js, "elementRef", |ctx| Ok(ctx.focus_handle()))?;
      signals::element_ref_to_js(&js, lurq::core::ElementRef::new(), focus)
    }),
  )?;

  Ok(natives)
}

/// What JS finds at a name: `{ name, seq }`, and `component` where it is a JS component of the engine that asks.
fn found<'js>(
  js: &Ctx<'js>,
  engine: u32,
  name: &str,
  seq: u64,
  entry: &crate::registry::Entry,
) -> rquickjs::Result<Value<'js>> {
  let found = Object::new(js.clone())?;
  found.set("name", name)?;
  found.set("seq", seq as f64)?;
  if let crate::registry::Entry::Js(component) = entry
    && component.engine() == engine
    && let Some(running) = runtime::running()
  {
    found.set("component", running.handles.get(js, component))?;
  }
  Ok(found.into_value())
}

/// The registry, as `"lurq"`'s `register`, `unregister` and `registry` reach it: `globalThis[Symbol.for("lurq.registry")]`.
pub(crate) fn install_registry<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<()> {
  fn registry(
    js: &Ctx<'_>,
  ) -> rquickjs::Result<(std::rc::Rc<crate::registry::Registry>, std::rc::Rc<runtime::Engine>)> {
    let registry = runtime::registry().ok_or_else(|| Exception::throw_internal(js, "lurq_js is not installed"))?;
    let engine = runtime::running().ok_or_else(|| Exception::throw_internal(js, "lurq_js is not running"))?;
    Ok((registry, engine))
  }
  let natives = Object::new(ctx.clone())?;
  natives.set(
    "register",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, name: String, component: Function<'js>| -> rquickjs::Result<f64> {
        let (registry, engine) = registry(&js)?;
        let handle = engine.handles.save(component.into_value());
        registry
          .register(&name, runtime::owner_of(engine.id), crate::registry::Entry::Js(handle))
          .map(|seq| seq as f64)
          .map_err(|why| Exception::throw_message(&js, &why))
      },
    )?,
  )?;
  natives.set(
    "unregister",
    Function::new(ctx.clone(), |js: Ctx<'js>, name: String| -> rquickjs::Result<bool> {
      let (registry, engine) = registry(&js)?;
      Ok(registry.unregister(&name, &runtime::owner_of(engine.id)))
    })?,
  )?;
  natives.set(
    "lookup",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, name: String| -> rquickjs::Result<Value<'js>> {
        let (_, engine) = registry(&js)?;
        match runtime::lookup(engine.id, &name) {
          Some((seq, entry)) => found(&js, engine.id, &name, seq, &entry),
          None => Ok(Value::new_undefined(js.clone())),
        }
      },
    )?,
  )?;
  natives.set(
    "list",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, point: String| -> rquickjs::Result<Value<'js>> {
        let (registry, engine) = registry(&js)?;
        let list = rquickjs::Array::new(js.clone())?;
        for (index, (seq, entry)) in registry.list(engine.id, &point).iter().enumerate() {
          list.set(index, found(&js, engine.id, &point, *seq, entry)?)?;
        }
        Ok(list.into_value())
      },
    )?,
  )?;
  let symbol: rquickjs::Symbol = ctx.eval("Symbol.for(\"lurq.registry\")")?;
  ctx.globals().set(symbol, natives)
}

fn save(js: &Ctx<'_>, value: Value<'_>) -> rquickjs::Result<Handle> {
  runtime::running()
    .map(|engine| engine.handles.save(value))
    .ok_or_else(|| Exception::throw_internal(js, "lurq_js is not running"))
}

/// What a JS component reads of the app as it is now and asks of it: words, the theme, the window, the screen.
fn app_natives<'js>(ctx: &Ctx<'js>, natives: &Object<'js>) -> rquickjs::Result<()> {
  use lurq::dynamic::ToDyn;

  natives.set(
    "t",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, key: String, args: Value<'js>| -> rquickjs::Result<String> {
        let mut pairs: Vec<(String, String)> = Vec::new();
        if let Some(args) = args.as_object() {
          for entry in args.props::<String, Value>() {
            let (name, value) = entry?;
            let text = match value.as_string() {
              Some(text) => text.to_string()?,
              None => js.globals().get::<_, Function>("String")?.call::<_, String>((value,))?,
            };
            pairs.push((name, text));
          }
        }
        with_ctx(&js, "t", |ctx| {
          Ok(if pairs.is_empty() {
            ctx.t(&key).to_string()
          } else {
            ctx.t_args(&key, pairs).to_string()
          })
        })
      },
    ),
  )?;

  natives.set(
    "breakpoint",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Option<String>> {
      with_ctx(&js, "breakpoint", |ctx| {
        Ok(
          ctx
            .breakpoint()
            .map(|breakpoint| crate::convert::snake(&format!("{breakpoint:?}"))),
        )
      })
    }),
  )?;

  natives.set(
    "reducedMotion",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<bool> {
      with_ctx(&js, "reducedMotion", |ctx| Ok(ctx.reduced_motion()))
    }),
  )?;

  natives.set(
    "safeArea",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Object<'js>> {
      let insets = with_ctx(&js, "safeArea", |ctx| Ok(ctx.safe_area()))?;
      let object = Object::new(js.clone())?;
      object.set("top", insets.top)?;
      object.set("right", insets.right)?;
      object.set("bottom", insets.bottom)?;
      object.set("left", insets.left)?;
      Ok(object)
    }),
  )?;

  natives.set(
    "appearance",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<String> {
      with_ctx(&js, "appearance", |ctx| {
        Ok(crate::convert::snake(&format!("{:?}", ctx.theme().appearance())))
      })
    }),
  )?;

  natives.set(
    "paletteColor",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, role: String| -> rquickjs::Result<Value<'js>> {
        let color = with_ctx(&js, "paletteColor", |ctx| {
          // A role by its name (`primary`, `muted-foreground`), or an extra color the app named.
          let wanted = role.replace('_', "-");
          let role = lurq::app::theme::ThemePalette::roles()
            .into_iter()
            .find(|known| known.as_str() == role || known.as_str() == wanted)
            .unwrap_or_else(|| lurq::app::theme::PaletteColor::extra(role.as_str()));
          ctx
            .theme()
            .palette()
            .try_get(role.clone())
            .ok_or_else(|| Exception::throw_message(&js, &format!("the palette has no color {}", role.as_str())))
        })?;
        crate::convert::from_dyn(&js, color.to_dyn())
      },
    ),
  )?;

  natives.set(
    "openUrl",
    Function::new(ctx.clone(), |js: Ctx<'js>, url: String| -> rquickjs::Result<()> {
      with_ctx(&js, "openUrl", |ctx| {
        ctx
          .open_url(&url)
          .map_err(|why| Exception::throw_message(&js, &format!("{url} was not opened: {why:?}")))
      })
    }),
  )?;

  natives.set(
    "share",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, url: String, title: Option<String>, text: Option<String>| -> rquickjs::Result<()> {
        with_ctx(&js, "share", |ctx| {
          let mut share = lurq::app::Share::url(url);
          if let Some(title) = title {
            share = share.title(title);
          }
          if let Some(text) = text {
            share = share.text(text);
          }
          ctx
            .share(share)
            .map_err(|why| Exception::throw_message(&js, &format!("not shared: {why:?}")))
        })
      },
    ),
  )?;

  natives.set(
    "scrollIntoView",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, element: Value<'js>| -> rquickjs::Result<()> {
        let Some(element) = signals::element_ref_of(&element) else {
          return Err(Exception::throw_type(&js, "ctx.scrollIntoView takes an element ref"));
        };
        with_ctx(&js, "scrollIntoView", |ctx| {
          ctx.scroll_into_view(&element);
          Ok(())
        })
      },
    ),
  )?;

  natives.set(
    "scrollToTop",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<()> {
      with_ctx(&js, "scrollToTop", |ctx| {
        ctx.scroll_to_top();
        Ok(())
      })
    }),
  )?;

  natives.set(
    "historyBack",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<()> {
      with_ctx(&js, "historyBack", |ctx| {
        ctx.history_back();
        Ok(())
      })
    }),
  )?;

  natives.set(
    "onClickOutside",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, element: Value<'js>, f: Function<'js>| -> rquickjs::Result<()> {
        let Some(element) = signals::element_ref_of(&element) else {
          return Err(Exception::throw_type(&js, "ctx.onClickOutside takes an element ref"));
        };
        let handler = owned(&js, f.into_value())?;
        with_ctx(&js, "onClickOutside", |ctx| {
          ctx.on_click_outside(element, move |event| {
            let event = event.to_dyn();
            call_back(&handler, "an outside press", move |js| {
              Ok(vec![crate::convert::from_dyn(js, event)?])
            });
          });
          Ok(())
        })
      },
    ),
  )?;

  // A value kept on the disk: what is kept under `key` now, and a function that keeps another (called from an
  // effect, after create, with the storage it holds).
  #[cfg(feature = "storage")]
  natives.set(
    "persistent",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, key: String| -> rquickjs::Result<Object<'js>> {
        let storage = with_ctx(&js, "persistent", |ctx| Ok(ctx.app_ref().persistent_storage()))?;
        let object = Object::new(js.clone())?;
        object.set("value", storage.value::<String>(&key))?;
        object.set(
          "save",
          Function::new(js.clone(), move |text: String| {
            if let Err(why) = storage.set_value(&key, text) {
              tracing::warn!(target: "lurq_js", "{key} was not kept: {why}");
            }
          }),
        )?;
        Ok(object)
      },
    ),
  )?;

  // A query of the app's cache, asked in a render: what it holds now, and what fetches it again.
  #[cfg(feature = "query")]
  natives.set(
    "query",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, name: String, args: String, fetch: Function<'js>| -> rquickjs::Result<Object<'js>> {
        let name: Arc<str> = name.into();
        let engine = runtime::running().ok_or_else(|| Exception::throw_message(&js, "no engine runs"))?;
        crate::queries::register(name.clone(), engine.handles.save(fetch.into_value()));
        let query = lurq::query::Query::<crate::queries::JsQuery>::new(crate::queries::JsQueryArgs {
          name,
          args: args.into(),
        });
        let handle = with_ctx(&js, "query", |ctx| Ok(ctx.query(query)))?;
        let object = Object::new(js.clone())?;
        let data = match handle.data() {
          Some(data) => crate::convert::from_dyn(&js, data.value())?,
          None => Value::new_undefined(js.clone()),
        };
        object.set("data", data)?;
        object.set("error", handle.error().map(|error| error.to_string()))?;
        object.set("loading", handle.loading())?;
        object.set("fetching", handle.fetching())?;
        let held = handle.clone();
        object.set("refresh", Function::new(js.clone(), move || held.refresh()))?;
        let held = handle;
        object.set("invalidate", Function::new(js.clone(), move || held.invalidate()))?;
        Ok(object)
      },
    ),
  )?;

  // The app's cache of queries, held: what invalidates a query by its name, after create (a mutation's success).
  #[cfg(feature = "query")]
  natives.set(
    "queries",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Object<'js>> {
      let client = with_ctx(&js, "queries", |ctx| Ok(ctx.query_client()))?;
      let object = Object::new(js.clone())?;
      object.set(
        "invalidate",
        Function::new(js.clone(), move |name: String, args: Value<'_>| {
          let name: Arc<str> = name.into();
          let args: Option<Arc<str>> = args.as_string().and_then(|args| args.to_string().ok()).map(Into::into);
          client.invalidate(lurq::query::QueryWhere::<crate::queries::JsQuery>::new(move |query| {
            query.name == name && args.as_ref().is_none_or(|args| query.args == *args)
          }));
        }),
      )?;
      Ok(object)
    }),
  )?;

  #[cfg(feature = "form")]
  natives.set(
    "form",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, options: Object<'js>| -> rquickjs::Result<Value<'js>> {
        let mut given = crate::forms::options(&js, options)?;
        let form_options = std::mem::replace(&mut given.options, lurq::components::FormOptions::new());
        let handle = with_creating(&js, "form", |ctx| Ok(ctx.form(form_options)))?;
        crate::forms::finish(&js, handle, given)
      },
    ),
  )?;

  #[cfg(feature = "router")]
  natives.set(
    "router",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, list: rquickjs::Array<'js>| -> rquickjs::Result<Value<'js>> {
        let mut next = 0;
        let routes = crate::router::routes(&js, &list, lurq::router::Routes::new(), &mut next)?;
        let router = with_creating(&js, "router", |ctx| Ok(ctx.router(routes)))?;
        crate::router::to_js(&js, crate::router::Held::Router(router))
      },
    ),
  )?;

  #[cfg(feature = "router")]
  natives.set(
    "navigator",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Value<'js>> {
      match with_ctx(&js, "navigator", |ctx| Ok(ctx.navigator()))? {
        Some(navigator) => crate::router::to_js(&js, crate::router::Held::Navigator(navigator)),
        None => Ok(Value::new_null(js.clone())),
      }
    }),
  )?;

  #[cfg(feature = "router")]
  natives.set(
    "routePath",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<String> {
      with_ctx(&js, "routePath", |ctx| Ok(ctx.route_path()))
    }),
  )?;

  #[cfg(feature = "router")]
  natives.set(
    "routeParams",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Object<'js>> {
      let params = with_ctx(&js, "routeParams", |ctx| Ok(ctx.route_params()))?;
      let object = Object::new(js.clone())?;
      for (name, value) in params.entries() {
        object.set(name, value)?;
      }
      Ok(object)
    }),
  )?;

  #[cfg(feature = "router")]
  natives.set(
    "routeQuery",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Object<'js>> {
      let query = with_ctx(&js, "routeQuery", |ctx| Ok(ctx.route_query()))?;
      let object = Object::new(js.clone())?;
      for (name, value) in query.entries() {
        object.set(name, value)?;
      }
      Ok(object)
    }),
  )?;

  // A link preview's fetcher of JS: what `<LinkPreview sharedFetcher>` asks a page's title and picture of.
  natives.set(
    "linkFetcher",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, fetch: Function<'js>| -> rquickjs::Result<Value<'js>> {
        let engine = runtime::running().ok_or_else(|| Exception::throw_message(&js, "no engine runs"))?;
        let fetcher: Arc<dyn lurq::resources::LinkFetcher> = Arc::new(crate::link_fetcher::JsLinkFetcher::new(
          engine.handles.save(fetch.into_value()),
        ));
        crate::opaque::native_to_js(&js, lurq::dynamic::NativeValue::new("link fetcher", fetcher))
      },
    ),
  )?;

  // A tokenizer of JS: what colors the code of a language lurq does not know.
  natives.set(
    "tokenizer",
    Function::new(
      ctx.clone(),
      |js: Ctx<'js>, tokens: Function<'js>| -> rquickjs::Result<Value<'js>> {
        let engine = runtime::running().ok_or_else(|| Exception::throw_message(&js, "no engine runs"))?;
        let tokenizer = lurq::code::CodeTokenizer::from(crate::tokenizer::JsTokenizer::new(
          engine.handles.save(tokens.into_value()),
        ));
        crate::opaque::native_to_js(&js, lurq::dynamic::NativeValue::new("tokenizer", tokenizer))
      },
    ),
  )?;

  // A text input's controller: what a token input or a text input is given, to select, insert and read the caret.
  natives.set(
    "textInputController",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Value<'js>> {
      crate::opaque::native_to_js(&js, lurq::dynamic::text_input_controller())
    }),
  )?;

  // A scroll state of the component's own: what a scroll area is given, and a back-to-top button follows.
  natives.set(
    "scrollState",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Value<'js>> {
      crate::opaque::native_to_js(&js, lurq::dynamic::scroll_state())
    }),
  )?;

  natives.set(
    "window",
    Function::new(ctx.clone(), |js: Ctx<'js>| -> rquickjs::Result<Object<'js>> {
      let window = with_ctx(&js, "window", |ctx| Ok(ctx.window()))?;
      window_to_js(&js, window)
    }),
  )?;

  Ok(())
}

/// The window a component is in, as JS asks things of it.
fn window_to_js<'js>(js: &Ctx<'js>, window: lurq::app::window::WindowHandle) -> rquickjs::Result<Object<'js>> {
  let object = Object::new(js.clone())?;
  let held = window.clone();
  object.set("title", Function::new(js.clone(), move || held.title()))?;
  let held = window.clone();
  object.set(
    "setTitle",
    Function::new(js.clone(), move |title: String| held.set_title(title)),
  )?;
  let held = window.clone();
  object.set("close", Function::new(js.clone(), move || held.close()))?;
  let held = window.clone();
  object.set("requestClose", Function::new(js.clone(), move || held.request_close()))?;
  let held = window.clone();
  object.set(
    "setMinimized",
    Function::new(js.clone(), move |on: bool| held.set_minimized(on)),
  )?;
  let held = window.clone();
  object.set(
    "setMaximized",
    Function::new(js.clone(), move |on: bool| held.set_maximized(on)),
  )?;
  let held = window.clone();
  object.set(
    "setFullScreen",
    Function::new(js.clone(), move |on: bool| held.set_full_screen(on)),
  )?;
  let held = window;
  object.set(
    "copyToClipboard",
    Function::new(js.clone(), move |text: String| held.copy_to_clipboard(text)),
  )?;
  Ok(object)
}
