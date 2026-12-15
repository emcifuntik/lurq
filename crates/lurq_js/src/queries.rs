//! lurq's queries from JS (design/js-bindings.md §19): data a JS function fetches, cached by its name and
//! arguments in the app's `QueryClient`, shared by every component that asks for it, fetched again when it is
//! invalidated.
//!
//! ```tsx
//! const user = ctx.query("user", [id], async (id) => (await fetch(`/users/${id}`)).json())
//! if (user.loading) return <Spinner />
//! ```
//!
//! A query of lurq runs a `Send` future; JS runs on the UI thread. The future asks the UI thread to call the JS
//! function, and waits for its promise.

use std::{
  collections::HashMap,
  future::Future,
  pin::Pin,
  sync::{Arc, Mutex},
  task::{Context, Poll, Waker},
};

use lurq::{
  dynamic::DynData,
  query::{QueryDefinition, QueryFuture},
};
use rquickjs::{Ctx, Function, Value};

use crate::{control::JsRuntimeHandle, handles::Handle, runtime};

/// Which JS query, and with what: its name, and its arguments as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct JsQueryArgs {
  pub(crate) name: Arc<str>,
  pub(crate) args: Arc<str>,
}

/// The family of every JS query.
pub(crate) struct JsQuery;

/// The JS function each query's name fetches by, and the UI thread it runs on.
struct Fetcher {
  function: Handle,
  ui: JsRuntimeHandle,
}

static FETCHERS: std::sync::OnceLock<Mutex<HashMap<Arc<str>, Fetcher>>> = std::sync::OnceLock::new();

fn fetchers() -> std::sync::MutexGuard<'static, HashMap<Arc<str>, Fetcher>> {
  FETCHERS
    .get_or_init(Mutex::default)
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
}

thread_local! {
  /// What another thread queues JS for this UI thread with.
  static UI: std::cell::OnceCell<JsRuntimeHandle> = const { std::cell::OnceCell::new() };
}

/// Fetches `name` by `function` from now on: the last component to ask for it says how.
pub(crate) fn register(name: Arc<str>, function: Handle) {
  let ui = UI.with(|ui| ui.get_or_init(JsRuntimeHandle::new).clone());
  fetchers().insert(name, Fetcher { function, ui });
}

/// What the fetch answers, once it settles, and who waits for it.
#[derive(Default)]
struct Slot {
  answer: Option<Result<DynData, Arc<str>>>,
  waker: Option<Waker>,
}

struct Reply(Arc<Mutex<Slot>>);

impl Future for Reply {
  type Output = Result<DynData, Arc<str>>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let mut slot = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match slot.answer.take() {
      Some(answer) => Poll::Ready(answer),
      None => {
        slot.waker = Some(cx.waker().clone());
        Poll::Pending
      }
    }
  }
}

fn settle(slot: &Arc<Mutex<Slot>>, answer: Result<DynData, Arc<str>>) {
  let waker = {
    let mut slot = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    slot.answer = Some(answer);
    slot.waker.take()
  };
  if let Some(waker) = waker {
    waker.wake();
  }
}

/// Calls the JS function of `args.name` with its arguments, on the UI thread, and settles `slot` with what its promise
/// gives.
fn fetch(args: JsQueryArgs, slot: Arc<Mutex<Slot>>) {
  let function = match fetchers().get(&args.name) {
    Some(fetcher) => fetcher.function.clone(),
    None => {
      return settle(
        &slot,
        Err(format!("no component asked for the query {}", args.name).into()),
      );
    }
  };
  let called = runtime::with_handle(&function, |engine, js| -> rquickjs::Result<()> {
    let function = engine.handles.get(&js, &function);
    let Some(function) = function.as_function() else {
      settle(&slot, Err("a query fetches by a function".into()));
      return Ok(());
    };
    let given: Value = js.json_parse(args.args.to_string())?;
    let arguments: Vec<Value> = match given.as_array() {
      Some(list) => list.iter::<Value>().collect::<rquickjs::Result<_>>()?,
      None => vec![given],
    };
    let mut call = rquickjs::function::Args::new(js.clone(), arguments.len());
    call.push_args(arguments)?;
    let promise: Value = function.call_arg(call)?;
    let (fulfilled, rejected) = (slot.clone(), slot.clone());
    let id = engine.id;
    let then = Function::new(js.clone(), move |js: Ctx<'_>, value: Value<'_>| {
      let read = runtime::with_engine(id, |engine, _| crate::convert::to_dyn(engine, &value, None));
      let answer = match read {
        Ok(Ok(value)) => {
          DynData::of(&value).ok_or_else(|| Arc::<str>::from("a query's data is data: no function or element"))
        }
        Ok(Err(why)) => Err(Arc::from(why)),
        Err(why) => Err(Arc::from(why.to_string())),
      };
      let _ = js;
      settle(&fulfilled, answer);
    })?;
    let catch = Function::new(js.clone(), move |js: Ctx<'_>, error: Value<'_>| {
      let why = crate::errors::thrown(&error);
      let _ = js;
      settle(&rejected, Err(Arc::from(why)));
    })?;
    engine
      .internal(&js, "settleQuery")
      .call::<_, ()>((promise, then, catch))?;
    Ok(())
  });
  match called {
    Ok(Ok(())) => {}
    Ok(Err(error)) => settle(&slot, Err(Arc::from(error.to_string()))),
    Err(unavailable) => settle(&slot, Err(Arc::from(unavailable.to_string()))),
  }
}

impl QueryDefinition for JsQuery {
  type Args = JsQueryArgs;
  type Data = DynData;
  type Error = Arc<str>;

  fn name() -> &'static str {
    "js"
  }

  fn run(args: Self::Args) -> QueryFuture<Self::Data, Self::Error> {
    let slot = Arc::new(Mutex::new(Slot::default()));
    let ui = fetchers().get(&args.name).map(|fetcher| fetcher.ui.clone());
    let waiting = Reply(slot.clone());
    match ui {
      Some(ui) => ui.run_on_ui(move || fetch(args, slot)),
      None => settle(
        &slot,
        Err(format!("no component asked for the query {}", args.name).into()),
      ),
    }
    Box::pin(waiting)
  }
}
