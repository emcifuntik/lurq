//! The runtime an app installs, and the QuickJS engine it starts on the UI thread (design/js-bindings.md §3.1, §4.1).

use std::{
  cell::{Cell, RefCell},
  collections::HashMap,
  fmt,
  path::PathBuf,
  rc::Rc,
  sync::Arc,
};

use lurq::app::App;
use rquickjs::{Context, Ctx, Function, Value};

use crate::{
  console,
  handles::{Handles, JsRef},
  modules,
};

const EVENT_MAKER: &str = r#"
(() => {
  const proto = {
    defaultPrevented: false,
    propagationStopped: false,
    preventDefault() { this.defaultPrevented = true },
    stopPropagation() { this.propagationStopped = true },
  }
  return (fields) => Object.assign(Object.create(proto), fields)
})()
"#;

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
  /// `(fields) => event`: an event object with `preventDefault()` and `stopPropagation()`.
  event_maker: Option<JsRef>,
  busy: Cell<bool>,
  context: Context,
  runtime: rquickjs::Runtime,
}

impl Engine {
  fn start(config: &Runtime) -> rquickjs::Result<Self> {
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
    let event_maker = context.with(|ctx| ctx.eval::<Value, _>(EVENT_MAKER).map(|maker| handles.save(maker)))?;
    Ok(Self {
      handles,
      event_maker: Some(event_maker),
      busy: Cell::new(false),
      context,
      runtime,
    })
  }

  /// The function that makes an event object for a handler.
  pub(crate) fn make_event<'js>(&self, ctx: &Ctx<'js>) -> Function<'js> {
    let maker = self.event_maker.as_ref().map(|maker| self.handles.get(ctx, maker));
    maker
      .and_then(|maker| maker.into_function())
      .expect("the event maker is made at start")
  }

  fn shut_down(&self) {
    self.handles.clear();
  }

  /// Runs `f` in the engine's context, then the jobs (promise continuations) it left.
  fn enter<R>(&self, f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> R {
    assert!(
      !self.busy.replace(true),
      "lurq_js: JS was entered from inside JS; code JS calls is given the Ctx it runs in"
    );
    self.handles.collect();
    let result = self.context.with(|ctx| {
      let result = f(self, ctx.clone());
      if let Err(error) = ctx.drain_jobs() {
        tracing::error!(target: "lurq_js", "a promise job threw: {error:?}");
      }
      result
    });
    self.busy.set(false);
    result
  }
}

impl Drop for Engine {
  fn drop(&mut self) {
    self.event_maker = None;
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
    let engine = Rc::new(Engine::start(&installed.config).map_err(|error| Unavailable::Failed(error.to_string()))?);
    installed.engine = Some(engine.clone());
    Ok(engine)
  })
}

/// Runs `f` with the app's JS, starting QuickJS if this is the first time.
pub(crate) fn with<R>(f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> Result<R, Unavailable> {
  let engine = engine()?;
  Ok(engine.enter(f))
}

/// Whether QuickJS has started on this thread.
pub fn started() -> bool {
  INSTALLED.with(|installed| {
    installed
      .borrow()
      .as_ref()
      .is_some_and(|installed| installed.engine.is_some())
  })
}

/// How many JS values the app's components and elements hold on this thread (the runtime's own not counted), after
/// freeing what was dropped: what a test of unmounting reads.
pub fn live_handles() -> usize {
  let running = INSTALLED.with(|installed| {
    installed
      .borrow()
      .as_ref()
      .and_then(|installed| installed.engine.clone())
  });
  running.map_or(0, |engine| {
    engine.enter(|engine, _| engine.handles.live() - usize::from(engine.event_maker.is_some()))
  })
}
