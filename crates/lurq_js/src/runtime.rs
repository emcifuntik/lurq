//! The runtime an app installs, and the QuickJS engine it starts on the UI thread (design/js-bindings.md §3.1, §4.1).

use std::{
  cell::{Cell, RefCell},
  collections::HashMap,
  fmt,
  path::PathBuf,
  ptr::NonNull,
  rc::Rc,
  sync::Arc,
};

use lurq::app::App;
use rquickjs::{Context, Ctx, Function, Value};

use crate::{
  Prop, console,
  handles::{Handles, JsRef},
  modules,
};

const INTERNALS: &str = include_str!("../js/internals.js");

/// What `console.log` and its siblings were called as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConsoleLevel {
  Log,
  Info,
  Warn,
  Error,
  Debug,
}

pub(crate) type ConsoleSink = Arc<dyn Fn(ConsoleLevel, &str) + Send + Sync>;

/// Reads a context the app provides, as the prop JS gets for it.
pub(crate) type ContextReader = Arc<dyn Fn(&mut lurq::app::ctx::Ctx) -> Option<Prop> + Send + Sync>;

/// The JavaScript runtime of an app: where its modules are, and what JS may reach. Made once at start and installed:
///
/// ```no_run
/// # let mut app = lurq::app::App::new();
/// lurq_js::Runtime::new().modules("ui").install(&mut app);
/// ```
///
/// QuickJS starts when the first JS component is mounted, not at [`install`](Self::install), so an app that never
/// shows one pays nothing for it. Every JS component of the app shares it and its modules.
pub struct Runtime {
  dir: Option<PathBuf>,
  sources: HashMap<String, String>,
  console: Option<ConsoleSink>,
  pub(crate) contexts: HashMap<String, ContextReader>,
}

impl Default for Runtime {
  fn default() -> Self {
    Self::new()
  }
}

impl fmt::Debug for Runtime {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("Runtime")
      .field("dir", &self.dir)
      .field("sources", &self.sources.keys().collect::<Vec<_>>())
      .finish_non_exhaustive()
  }
}

impl Runtime {
  pub fn new() -> Self {
    Self {
      dir: None,
      sources: HashMap::new(),
      console: None,
      contexts: HashMap::new(),
    }
  }

  /// The folder an app's modules are read from. A module is named by its path in it (`"settings.tsx"`,
  /// `"widgets/chart.tsx"`); a relative path is from the process's current folder, so an app in development names
  /// it from its crate: `concat!(env!("CARGO_MANIFEST_DIR"), "/ui")`.
  pub fn modules(mut self, dir: impl Into<PathBuf>) -> Self {
    self.dir = Some(dir.into());
    self
  }

  /// A module given as its source, under the name it is imported by: what the app embeds
  /// (`include_str!("../ui/main.tsx")`). It wins over a file of the same name.
  pub fn module(mut self, name: impl Into<String>, source: impl Into<String>) -> Self {
    self
      .sources
      .insert(modules::normalize_name(&name.into()), source.into());
    self
  }

  /// Where `console.log`, `console.warn` and the rest go. Without one, to `tracing` (target `lurq_js`).
  pub fn console(mut self, sink: impl Fn(ConsoleLevel, &str) + Send + Sync + 'static) -> Self {
    self.console = Some(Arc::new(sink));
    self
  }

  /// Lets JS read a context the app provides (`ctx.provide(value)` in a Rust component above it): in a JS component's
  /// `create`, `ctx.useContext("name")` is `to_prop` of the nearest value of type `T`, or `undefined` if none is
  /// provided above it. A signal in it (`Prop::Signal`) keeps the JS side reading what changes.
  pub fn context<T: Clone + Send + Sync + 'static>(
    mut self,
    name: impl Into<String>,
    to_prop: impl Fn(&T) -> Prop + Send + Sync + 'static,
  ) -> Self {
    self.contexts.insert(
      name.into(),
      Arc::new(move |ctx| ctx.use_context::<T>().map(|value| to_prop(&value))),
    );
    self
  }

  /// Makes this the runtime of the app's JS components, on this thread, the thread the app's trees run on. Installing
  /// again replaces the runtime: what the old one held is dropped.
  pub fn install(self, _app: &mut App) {
    let config = Rc::new(self);
    INSTALLED.with(|installed| {
      let old = installed.replace(Some(Installed { config, engine: None }));
      if let Some(Installed {
        engine: Some(engine), ..
      }) = old
      {
        engine.shut_down();
      }
    });
  }
}

/// Why JS could not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unavailable {
  NotInstalled,
  Failed(String),
}

impl fmt::Display for Unavailable {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::NotInstalled => f.write_str("no lurq_js::Runtime is installed on this thread"),
      Self::Failed(why) => write!(f, "QuickJS did not start: {why}"),
    }
  }
}

struct Installed {
  config: Rc<Runtime>,
  engine: Option<Rc<Engine>>,
}

thread_local! {
  static INSTALLED: RefCell<Option<Installed>> = const { RefCell::new(None) };
}

/// QuickJS, started. Field order is drop order: the handles' values go before the context and the runtime.
pub(crate) struct Engine {
  pub(crate) handles: Handles,
  /// What lurq_js's own JS (`js/internals.js`) gives it: `makeEvent`, `instantiate`, `shallowEqual`.
  internals: Option<JsRef>,
  pub(crate) config: Rc<Runtime>,
  /// The context of the `Context::with` running on this thread, while one runs: what JS that Rust code called from
  /// JS runs in again, without locking the runtime a second time (QuickJS's lock is not reentrant).
  current: Cell<Option<NonNull<rquickjs::qjs::JSContext>>>,
  context: Context,
  runtime: rquickjs::Runtime,
}

impl Engine {
  fn start(config: Rc<Runtime>) -> rquickjs::Result<Self> {
    let runtime = rquickjs::Runtime::new()?;
    let sources = Rc::new(modules::Sources::new(config.dir.clone(), config.sources.clone()));
    runtime.set_loader(
      modules::ModuleResolver::new(sources.clone()),
      modules::ModuleLoader::new(sources),
    );
    let context = Context::full(&runtime)?;
    let sink = config.console.clone().unwrap_or_else(|| Arc::new(console::to_tracing));
    context.with(|ctx| console::install(&ctx, sink))?;
    let handles = Handles::default();
    let internals = context.with(|ctx| {
      let make: Function = ctx.eval(INTERNALS)?;
      let internals: Value = make.call((crate::native::natives(&ctx)?,))?;
      Ok::<_, rquickjs::Error>(handles.save(internals))
    })?;
    Ok(Self {
      handles,
      internals: Some(internals),
      config,
      current: Cell::new(None),
      context,
      runtime,
    })
  }

  /// One of lurq_js's own JS functions, by name.
  pub(crate) fn internal<'js>(&self, ctx: &Ctx<'js>, name: &str) -> Function<'js> {
    let internals = self
      .internals
      .as_ref()
      .map(|internals| self.handles.get(ctx, internals));
    internals
      .and_then(|internals| internals.into_object())
      .and_then(|internals| internals.get::<_, Function>(name).ok())
      .unwrap_or_else(|| panic!("lurq_js's internal {name} is made at start"))
  }

  /// The function that makes an event object for a handler.
  pub(crate) fn make_event<'js>(&self, ctx: &Ctx<'js>) -> Function<'js> {
    self.internal(ctx, "makeEvent")
  }

  fn shut_down(&self) {
    self.handles.clear();
  }

  /// Runs `f` in the engine's context, then the jobs (promise continuations) it left. Called again from inside (Rust
  /// that JS called, calling JS: a memo, an effect, a callback), it runs `f` in the context already entered.
  fn enter<R>(&self, f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> R {
    if let Some(raw) = self.current.get() {
      // Safety: `current` is set only while `Context::with` below runs on this thread, which holds the runtime's
      // lock; this call is inside it, and the `Ctx` does not outlive `f`.
      let ctx = unsafe { Ctx::from_raw(raw) };
      return f(self, ctx);
    }
    self.handles.collect();
    self.context.with(|ctx| {
      struct Leave<'a>(&'a Cell<Option<NonNull<rquickjs::qjs::JSContext>>>);
      impl Drop for Leave<'_> {
        fn drop(&mut self) {
          self.0.set(None);
        }
      }
      self.current.set(Some(ctx.as_raw()));
      let leave = Leave(&self.current);
      let result = f(self, ctx.clone());
      if let Err(error) = ctx.drain_jobs() {
        tracing::error!(target: "lurq_js", "a promise job threw: {error:?}");
      }
      drop(leave);
      result
    })
  }
}

impl Drop for Engine {
  fn drop(&mut self) {
    self.internals = None;
    self.handles.collect();
    self.handles.clear();
    self.runtime.run_gc();
  }
}

fn engine() -> Result<Rc<Engine>, Unavailable> {
  INSTALLED.with(|installed| {
    let mut installed = installed.borrow_mut();
    let installed = installed.as_mut().ok_or(Unavailable::NotInstalled)?;
    if let Some(engine) = &installed.engine {
      return Ok(engine.clone());
    }
    let engine =
      Rc::new(Engine::start(installed.config.clone()).map_err(|error| Unavailable::Failed(error.to_string()))?);
    installed.engine = Some(engine.clone());
    Ok(engine)
  })
}

/// Runs `f` with the app's JS, starting QuickJS if this is the first time.
pub(crate) fn with<R>(f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> Result<R, Unavailable> {
  let engine = engine()?;
  Ok(engine.enter(f))
}

/// The engine running on this thread, if one is: what Rust code that JS called reads its handles from.
pub(crate) fn running() -> Option<Rc<Engine>> {
  INSTALLED.with(|installed| {
    installed
      .borrow()
      .as_ref()
      .and_then(|installed| installed.engine.clone())
  })
}

/// Whether QuickJS has started on this thread.
pub fn started() -> bool {
  running().is_some()
}

/// How many JS values the app's components and elements hold on this thread (the runtime's own not counted), after
/// freeing what was dropped: what a test of unmounting reads.
///
/// It runs QuickJS's collector first: a JS object in a cycle (a signal held by the closure of a component's render,
/// which the signal's own value refers to) is freed only by it.
pub fn live_handles() -> usize {
  running().map_or(0, |engine| {
    for _ in 0..3 {
      engine.runtime.run_gc();
      engine.enter(|engine, _| engine.handles.collect());
    }
    engine.enter(|engine, _| engine.handles.live() - usize::from(engine.internals.is_some()))
  })
}
