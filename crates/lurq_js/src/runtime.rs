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
  handles::{Handle, Handles},
  modules,
  scheduler::Scheduler,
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
  assets: HashMap<String, Arc<[u8]>>,
  bundle: Option<Arc<crate::bundle::Bundle>>,
  console: Option<ConsoleSink>,
  pub(crate) contexts: HashMap<String, ContextReader>,
  given: Vec<crate::given::Given>,
  #[cfg(feature = "tokio")]
  tokio: Option<tokio::runtime::Handle>,
  hot_reload: bool,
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
      .field("given", &self.given.iter().map(|given| &given.name).collect::<Vec<_>>())
      .finish_non_exhaustive()
  }
}

impl Runtime {
  pub fn new() -> Self {
    Self {
      dir: None,
      sources: HashMap::new(),
      assets: HashMap::new(),
      bundle: None,
      console: None,
      contexts: HashMap::new(),
      given: Vec::new(),
      #[cfg(feature = "tokio")]
      tokio: None,
      hot_reload: false,
    }
  }

  fn give(mut self, given: crate::given::Given) -> Self {
    self.given.retain(|old| old.name != given.name);
    self.given.push(given);
    self
  }

  /// A Rust function JS imports from `"app"` by `name`: `import { saveNote } from "app"`. Its arguments are
  /// [`FromJs`](crate::FromJs) and its result [`IntoJs`](crate::IntoJs) (a `Result`'s `Err` thrown with its text), or a
  /// future of one, which JS gets as a promise. What it needs of the app, it captures.
  ///
  /// A synchronous one runs at once on the UI thread, so it is quick; disk and network are async. A future runs on
  /// the UI thread, polled when it is woken: work that blocks goes to a thread of its own, its result sent back (a
  /// channel's receiver awaited). A panic is thrown as an `Error`; the app goes on.
  ///
  /// ```no_run
  /// # let mut app = lurq::app::App::new();
  /// lurq_js::Runtime::new()
  ///   .function("add", |a: f64, b: f64| a + b)
  ///   .function("load", |name: String| async move { format!("hello {name}") })
  ///   .install(&mut app);
  /// ```
  pub fn function<Args, F: crate::JsFunction<Args>>(self, name: impl Into<String>, f: F) -> Self {
    self.give(Self::function_given(name.into(), f))
  }

  pub(crate) fn function_given<Args, F: crate::JsFunction<Args>>(name: String, f: F) -> crate::given::Given {
    let call: crate::given::Call = Rc::new(move |arguments| f.call(arguments));
    let types = Rc::new(|declarations: &mut crate::Declarations, name: &str| {
      let (parameters, returns) = F::ts(declarations);
      format!("  export function {name}({}): {returns}\n", parameters.join(", "))
    });
    crate::given::Given::function(name, call, types)
  }

  /// A Rust value JS imports from `"app"` by `name`, with the methods `#[lurq_js::methods]` gave its type: one
  /// living value, not a copy. The runtime keeps it; an app that keeps a clone (its data in an `Arc`, its state in
  /// signals) sees what JS does to it.
  pub fn object<T: crate::JsMethods>(self, name: impl Into<String>, value: T) -> Self {
    self.give(crate::given::Given::object(name.into(), value))
  }

  /// A Rust type JS makes instances of with `new`, imported from `"app"` by `name`: `#[lurq_js::class]` on it, and
  /// `#[lurq_js::methods]` with a `#[constructor]`. An instance's value is dropped when JS's collector frees it.
  pub fn class<T: crate::JsClass>(self, name: impl Into<String>) -> Self {
    self.give(crate::given::Given::class::<T>(name.into()))
  }

  /// A Rust component JS places as an element, imported from `"app"` by `name`: `<SalesChart data={rows} />`. Its
  /// props are made from JSX's by their [`FromJs`](crate::FromJs) (`#[derive(lurq_js::FromJs)]`), keys in camelCase.
  pub fn component<C>(self, name: impl Into<String>) -> Self
  where
    C: lurq::app::component::Component,
    C::Props: crate::FromJs + Clone,
  {
    self.give(crate::given::Given::component::<C>(name.into()))
  }

  /// The TypeScript of the module `"app"`: what [`function`](Self::function), [`object`](Self::object),
  /// [`class`](Self::class) and [`component`](Self::component) gave, and the types they take and return.
  pub fn types(&self) -> String {
    crate::given::types(&self.given)
  }

  /// Writes [`types`](Self::types) to `path` (`ui/app.d.ts`), for an app's `tsconfig.json` to include: run in
  /// development, or from a test. Writes only when it changed.
  pub fn write_types(&self, path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
    let text = self.types();
    // A checkout may have turned the lines' ends into CRLF: the same text.
    if std::fs::read_to_string(path.as_ref()).is_ok_and(|old| old.replace("\r\n", "\n") == text) {
      return Ok(());
    }
    std::fs::write(path, text)
  }

  /// The folder an app's modules are read from. A module is named by its path in it (`"settings.tsx"`,
  /// `"widgets/chart.tsx"`); a relative path is from the process's current folder, so an app in development names
  /// it from its crate: `concat!(env!("CARGO_MANIFEST_DIR"), "/ui")`.
  pub fn modules(mut self, dir: impl Into<PathBuf>) -> Self {
    self.dir = Some(dir.into());
    self
  }

  #[cfg(feature = "app")]
  pub(crate) fn has_modules(&self) -> bool {
    self.dir.is_some()
  }

  /// A module given as its source, under the name it is imported by: what the app embeds
  /// (`include_str!("../ui/main.tsx")`). It wins over a file of the same name.
  pub fn module(mut self, name: impl Into<String>, source: impl Into<String>) -> Self {
    self
      .sources
      .insert(modules::normalize_name(&name.into()), source.into());
    self
  }

  /// A picture, a video or a sound under `name`, as a module of the app's: `import logo from "./logo.png"` in a
  /// module imports it, and `<Picture src="logo.png">` names it. For a file built into the app
  /// (`include_bytes!`); a file in the module folder needs none.
  pub fn asset(mut self, name: impl Into<String>, bytes: impl Into<Arc<[u8]>>) -> Self {
    self.assets.insert(modules::normalize_name(&name.into()), bytes.into());
    self
  }

  /// The app's modules compiled when it was built: `Runtime::new().bundle(lurq_js::include_modules!())`, with
  /// [`build::modules`](crate::build::modules) in `build.rs` (needs no compiler when the app runs). A module given as
  /// its source ([`module`](Self::module)) wins over the bundle's, and the bundle's over a file of the module folder.
  ///
  /// # Panics
  ///
  /// If another lurq_js or another QuickJS wrote it: bytecode is loaded only by what wrote it.
  pub fn bundle(mut self, bytes: &[u8]) -> Self {
    match crate::bundle::Bundle::read(bytes) {
      Ok(bundle) => self.bundle = Some(Arc::new(bundle)),
      Err(why) => panic!("the bundle of the app's modules is not loaded: {why}"),
    }
    self
  }

  /// Loads the app's modules again when a file of the module folder changes (hot reload, [`reload`](crate::reload)):
  /// for development. Each JS component placed from Rust is mounted anew, its state lost; a file that does not
  /// compile draws its error in the component's place until it does.
  pub fn hot_reload(mut self, hot_reload: bool) -> Self {
    self.hot_reload = hot_reload;
    self
  }

  /// Where `console.log`, `console.warn` and the rest go. Without one, to `tracing` (target `lurq_js`).
  pub fn console(mut self, sink: impl Fn(ConsoleLevel, &str) + Send + Sync + 'static) -> Self {
    self.console = Some(Arc::new(sink));
    self
  }

  /// The Tokio runtime the futures of the app's functions run on when they ask for it ([`on_tokio`](crate::on_tokio),
  /// `#[on_tokio]` on an async method): what is not quick and not for the UI thread, such as a database's queries.
  /// Without it they run on the Tokio runtime the UI thread is in, if any, or on the UI thread.
  #[cfg(feature = "tokio")]
  pub fn tokio(mut self, handle: tokio::runtime::Handle) -> Self {
    self.tokio = Some(handle);
    self
  }

  #[cfg(feature = "tokio")]
  pub(crate) fn tokio_handle(&self) -> Option<tokio::runtime::Handle> {
    self.tokio.clone()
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
  ///
  /// What it answers changes what JS has while the app runs, from any thread ([`JsRuntimeHandle`](crate::JsRuntimeHandle)).
  pub fn install(self, _app: &mut App) -> crate::JsRuntimeHandle {
    let gifts = Rc::new(crate::given::Gifts::new(self.given.clone()));
    let watcher = self
      .hot_reload
      .then(|| self.dir.clone())
      .flatten()
      .map(crate::reload::Watcher::start);
    let config = Rc::new(self);
    INSTALLED.with(|installed| {
      let old = installed.replace(Some(Installed {
        config,
        registry: Rc::default(),
        gifts,
        main: None,
        others: HashMap::new(),
        main_id: 0,
        next_engine: 1,
        loaded: HashMap::new(),
        on_plugin_error: None,
        generation: lurq::core::Signal::new(0),
        _watcher: watcher,
      }));
      if let Some(old) = old {
        for engine in old.main.iter().chain(old.others.values()) {
          engine.shut_down();
        }
      }
    });
    crate::JsRuntimeHandle::new()
  }
}

/// Why JS could not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unavailable {
  NotInstalled,
  Failed(String),
  /// The engine was a plugin's, and it was unloaded.
  Gone,
}

impl fmt::Display for Unavailable {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::NotInstalled => f.write_str("no lurq_js::Runtime is installed on this thread"),
      Self::Failed(why) => write!(f, "QuickJS did not start: {why}"),
      Self::Gone => f.write_str("its plugin was unloaded"),
    }
  }
}

struct Installed {
  config: Rc<Runtime>,
  /// The components registered by name, and the extension points.
  registry: Rc<crate::registry::Registry>,
  /// What the app gives JS, as it is now.
  gifts: Rc<crate::given::Gifts>,
  /// The app's engine, once it started: id 0.
  main: Option<Rc<Engine>>,
  /// The engines of plugins, by id.
  others: HashMap<u32, Rc<Engine>>,
  /// The id the app's engine runs under now.
  main_id: u32,
  next_engine: u32,
  /// The modules and plugins loaded while the app runs, by the id `load` gave them: a plugin's engine, if one.
  loaded: HashMap<u64, Loaded>,
  /// How many times the app's modules were loaded again (hot reload): what a JS component placed from Rust is keyed
  /// by, so that it is mounted anew with the new code.
  generation: lurq::core::Signal<u64>,
  /// Watches the module folder while the runtime is installed, for hot reload.
  _watcher: Option<crate::reload::Watcher>,
  /// What the app hears of a plugin that failed.
  on_plugin_error: Option<PluginErrors>,
}

/// A module or a plugin `load` loaded: a plugin's engine, or, for a module of the app's, what loads it again.
struct Loaded {
  engine: Option<u32>,
  path: String,
  source: Option<String>,
}

/// How many times the app's modules were loaded again, read where a render reads it: a JS component placed from Rust
/// is mounted anew when it changes.
pub(crate) fn generation() -> u64 {
  installed(|installed| installed.generation.clone())
    .map(|generation| generation.get())
    .unwrap_or(0)
}

/// Loads the app's modules again, as hot reload does when a file of the module folder changed: the app's engine is
/// started anew from the files, what its JS registered goes, the modules `load` ran run again, and every JS component
/// placed from Rust is mounted anew, its state lost. Plugins stay as they are.
pub fn reload() {
  let Ok((old, generation, registry, trusted)) = installed(|installed| {
    let trusted: Vec<(u64, String, Option<String>)> = installed
      .loaded
      .iter()
      .filter(|(_, loaded)| loaded.engine.is_none())
      .map(|(module, loaded)| (*module, loaded.path.clone(), loaded.source.clone()))
      .collect();
    for (module, ..) in &trusted {
      installed.loaded.remove(module);
    }
    // The next start of the app's engine has an id of its own: what holds a handle of this one finds it gone.
    let old_id = installed.main_id;
    installed.main_id = installed.next_engine;
    installed.next_engine += 1;
    (
      installed.main.take().map(|old| (old, old_id)),
      installed.generation.clone(),
      installed.registry.clone(),
      trusted,
    )
  }) else {
    return;
  };
  if let Some((old, old_id)) = old {
    registry.remove_engine(old_id);
    old.shut_down();
    drop(old);
  }
  let mut trusted = trusted;
  trusted.sort_by_key(|(module, ..)| *module);
  for (module, path, source) in trusted {
    if let Err(why) = load(module, &path, source, None) {
      tracing::error!(target: "lurq_js", "{path} did not load again: {why}");
    }
  }
  generation.update(|generation| *generation += 1);
}

/// What the app hears of a plugin that failed: its name and what went wrong.
pub(crate) type PluginErrors = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// The app's own engine, whichever it is now: each start of it (a reload starts it anew) has an id of its own, so that
/// a handle of the one before is not read in the next.
pub(crate) const MAIN: u32 = u32::MAX;

/// Whether `id` is the app's engine: [`MAIN`], or the id of the one running now.
pub(crate) fn is_main(id: u32) -> bool {
  id == MAIN || installed(|installed| installed.main_id == id).unwrap_or(false)
}

thread_local! {
  static INSTALLED: RefCell<Option<Installed>> = const { RefCell::new(None) };
  /// The engines entered on this thread, innermost last: the one JS runs in now is the last.
  static ENTERED: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// What an engine starts with: its modules, what it sees of the app's, and its plugin.
pub(crate) struct Setup {
  dir: Option<PathBuf>,
  sources: HashMap<String, String>,
  assets: HashMap<String, Arc<[u8]>>,
  bundle: Option<Arc<crate::bundle::Bundle>>,
  visible: modules::Visible,
  plugin: Option<Rc<crate::plugin::Running>>,
}

impl Setup {
  fn main(config: &Runtime) -> Self {
    Self {
      dir: config.dir.clone(),
      sources: config.sources.clone(),
      assets: config.assets.clone(),
      bundle: config.bundle.clone(),
      visible: None,
      plugin: None,
    }
  }
}

/// QuickJS, started. Field order is drop order: the handles' values go before the context and the runtime.
pub(crate) struct Engine {
  /// Which engine of the thread it is: [`MAIN`], or a plugin's.
  pub(crate) id: u32,
  pub(crate) scheduler: Scheduler,
  /// What makes an instance of each Rust type the app gave JS.
  pub(crate) wraps: RefCell<crate::given::Wraps>,
  /// What the app gives JS, of which this engine sees `visible`.
  pub(crate) gifts: Rc<crate::given::Gifts>,
  pub(crate) visible: modules::Visible,
  /// The plugin it runs, for a plugin's engine.
  pub(crate) plugin: Option<Rc<crate::plugin::Running>>,
  /// How many JS components of it are mounted: an unloaded plugin's engine goes when none is.
  components: Cell<usize>,
  /// Promises rejected with nothing to handle them yet: told of once the jobs ran, if still nothing handles them.
  rejected: RefCell<Vec<(Handle, String)>>,
  pub(crate) handles: Handles,
  /// What lurq_js's own JS (`js/internals.js`) gives it: `makeEvent`, `instantiate`, `shallowEqual`.
  internals: Option<Handle>,
  pub(crate) config: Rc<Runtime>,
  pub(crate) sources: Rc<modules::Sources>,
  /// The context of the `Context::with` running on this thread, while one runs: what JS that Rust code called from
  /// JS runs in again, without locking the runtime a second time (QuickJS's lock is not reentrant).
  current: Cell<Option<NonNull<rquickjs::qjs::JSContext>>>,
  context: Context,
  runtime: rquickjs::Runtime,
}

impl Engine {
  fn start(id: u32, config: Rc<Runtime>, gifts: Rc<crate::given::Gifts>, setup: Setup) -> rquickjs::Result<Self> {
    let Setup {
      dir,
      sources,
      assets,
      bundle,
      visible,
      plugin,
    } = setup;
    let runtime = rquickjs::Runtime::new()?;
    if let Some(plugin) = &plugin {
      if let Some(bytes) = plugin.plugin.memory_limit {
        runtime.set_memory_limit(bytes);
      }
      if plugin.plugin.time_limit.is_some() {
        let deadline = plugin.deadline.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
          deadline
            .get()
            .is_some_and(|deadline| std::time::Instant::now() >= deadline)
        })));
      }
    }
    let sources = Rc::new(modules::Sources::new(
      dir,
      sources,
      assets,
      gifts.clone(),
      visible.clone(),
      bundle,
    ));
    runtime.set_loader(
      modules::ModuleResolver::new(sources.clone()),
      modules::ModuleLoader::new(sources.clone()),
    );
    runtime.set_host_promise_rejection_tracker(Some(Box::new(move |_ctx, promise, reason, handled| {
      if let Some(engine) = engine_of(id) {
        engine.track_rejection(promise, reason, handled);
      }
    })));
    let context = Context::full(&runtime)?;
    let sink = config.console.clone().unwrap_or_else(|| Arc::new(console::to_tracing));
    context.with(|ctx| {
      console::install(&ctx, sink)?;
      // A plugin fetches from the hosts it was granted, and has no `fetch` without.
      let hosts = plugin.as_ref().map(|plugin| plugin.plugin.fetch.clone());
      crate::globals::install(&ctx, hosts)?;
      crate::native::install_registry(&ctx)
    })?;
    let handles = Handles::new(id);
    let (internals, wraps) = context.with(|ctx| {
      let given = gifts.visible(|name| modules::sees(&visible, name));
      let wraps = crate::given::install(&ctx, &given, &handles)?;
      let make: Function = ctx.eval(INTERNALS)?;
      let internals: Value = make.call((crate::native::natives(&ctx)?,))?;
      Ok::<_, rquickjs::Error>((handles.save(internals), wraps))
    })?;
    Ok(Self {
      id,
      scheduler: Scheduler::new(id),
      rejected: RefCell::default(),
      handles,
      internals: Some(internals),
      wraps: RefCell::new(wraps),
      gifts,
      visible,
      plugin,
      components: Cell::new(0),
      config,
      sources,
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
    self.scheduler.clear();
    self.rejected.borrow_mut().clear();
    self.handles.clear();
  }

  fn track_rejection(&self, promise: Value<'_>, reason: Value<'_>, handled: bool) {
    if handled {
      let ctx = promise.ctx().clone();
      self
        .rejected
        .borrow_mut()
        .retain(|(rejected, _)| self.handles.get(&ctx, rejected) != promise);
    } else {
      let why = crate::errors::thrown(&reason);
      self.rejected.borrow_mut().push((self.handles.save(promise), why));
    }
  }

  /// Tells of the promises rejected that nothing handled by the time the jobs ran.
  fn tell_rejections(&self) {
    for (_, why) in self.rejected.borrow_mut().drain(..) {
      tracing::error!(target: "lurq_js", "a promise was rejected and nothing handled it: {why}");
    }
  }

  /// Runs `f` in the engine's context, then the jobs (promise continuations) it left. Called again from inside (Rust
  /// that JS called, calling JS: a memo, an effect, a callback), it runs `f` in the context already entered.
  fn enter<R>(&self, f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> R {
    struct Entered;
    impl Drop for Entered {
      fn drop(&mut self) {
        ENTERED.with(|entered| entered.borrow_mut().pop());
      }
    }
    ENTERED.with(|entered| entered.borrow_mut().push(self.id));
    let _entered = Entered;
    if let Some(raw) = self.current.get() {
      // Safety: `current` is set only while `Context::with` below runs on this thread, which holds the runtime's
      // lock; this call is inside it, and the `Ctx` does not outlive `f`.
      let ctx = unsafe { Ctx::from_raw(raw) };
      return f(self, ctx);
    }
    self.handles.collect();
    // A call into a plugin with a time limit ends by then: its interrupt handler stops it.
    let limited = self
      .plugin
      .as_ref()
      .and_then(|plugin| plugin.plugin.time_limit.map(|limit| (plugin.deadline.clone(), limit)));
    struct Unlimit(Option<Rc<Cell<Option<std::time::Instant>>>>);
    impl Drop for Unlimit {
      fn drop(&mut self) {
        if let Some(deadline) = &self.0 {
          deadline.set(None);
        }
      }
    }
    let _unlimit = Unlimit(limited.map(|(deadline, limit)| {
      deadline.set(Some(std::time::Instant::now() + limit));
      deadline
    }));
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
      // A job that throws stops the drain; the next call goes on with the rest.
      // A job belongs to no component.
      crate::owner::within(None, || {
        while let Err(error) = ctx.drain_jobs() {
          tracing::error!(target: "lurq_js", "a promise job threw: {error:?}");
        }
      });
      self.tell_rejections();
      drop(leave);
      result
    })
  }
}

impl Drop for Engine {
  fn drop(&mut self) {
    self.scheduler.clear();
    self.rejected.get_mut().clear();
    self.internals = None;
    self.handles.collect();
    self.handles.clear();
    self.runtime.run_gc();
  }
}

/// The app's engine, started if this is the first time.
fn main_engine() -> Result<Rc<Engine>, Unavailable> {
  INSTALLED.with(|installed| {
    let mut installed = installed.borrow_mut();
    let installed = installed.as_mut().ok_or(Unavailable::NotInstalled)?;
    if let Some(engine) = &installed.main {
      return Ok(engine.clone());
    }
    let engine = Rc::new(
      Engine::start(
        installed.main_id,
        installed.config.clone(),
        installed.gifts.clone(),
        Setup::main(&installed.config),
      )
      .map_err(|error| Unavailable::Failed(error.to_string()))?,
    );
    installed.main = Some(engine.clone());
    Ok(engine)
  })
}

/// The engine of this id, if it lives.
pub(crate) fn engine_of(id: u32) -> Option<Rc<Engine>> {
  INSTALLED.with(|installed| {
    let installed = installed.borrow();
    let installed = installed.as_ref()?;
    if id == MAIN || id == installed.main_id {
      installed.main.clone()
    } else {
      installed.others.get(&id).cloned()
    }
  })
}

/// Runs `f` in the engine JS runs in now (Rust that JS called, calling JS again), or else the app's, starting QuickJS
/// if this is the first time.
pub(crate) fn with<R>(f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> Result<R, Unavailable> {
  let engine = match current_id().and_then(engine_of) {
    Some(engine) => engine,
    None => main_engine()?,
  };
  Ok(engine.enter(f))
}

/// Runs `f` in the engine of this id: the app's is started if need be, a plugin's that was unloaded is gone.
pub(crate) fn with_engine<R>(id: u32, f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> Result<R, Unavailable> {
  let engine = if is_main(id) {
    main_engine()?
  } else {
    engine_of(id).ok_or(Unavailable::Gone)?
  };
  Ok(engine.enter(f))
}

/// Runs `f` in the engine the handle's value is in.
pub(crate) fn with_handle<R>(handle: &Handle, f: impl FnOnce(&Engine, Ctx<'_>) -> R) -> Result<R, Unavailable> {
  with_engine(handle.engine(), f)
}

fn installed<R>(f: impl FnOnce(&mut Installed) -> R) -> Result<R, Unavailable> {
  INSTALLED.with(|installed| installed.borrow_mut().as_mut().map(f).ok_or(Unavailable::NotInstalled))
}

/// The engines started on this thread: the app's, then the plugins'.
fn engines() -> Vec<Rc<Engine>> {
  installed(|installed| {
    installed
      .main
      .iter()
      .chain(installed.others.values())
      .cloned()
      .collect()
  })
  .unwrap_or_default()
}

/// Gives JS `given` while the app runs: in place of what had its name, into every engine that sees it.
pub(crate) fn give(given: crate::given::Given) -> Result<(), Unavailable> {
  let (gifts, registry) = installed(|installed| (installed.gifts.clone(), installed.registry.clone()))?;
  gifts.add(given.clone());
  // A Rust component is found by its name too.
  registry.touch();
  for engine in engines() {
    if modules::sees(&engine.visible, &given.name) {
      let installed =
        engine.enter(|engine, ctx| crate::given::install_one(&ctx, &given, &engine.handles, &engine.wraps));
      if let Err(error) = installed {
        tracing::error!(target: "lurq_js", "{} was not given to JS: {error}", given.name);
      }
    }
  }
  Ok(())
}

/// Takes away what the app gave or registered under `name`: what JS holds of it throws, a component at it shows its
/// fallback.
pub(crate) fn take_away(name: &str) -> Result<(), Unavailable> {
  let (gifts, registry) = installed(|installed| (installed.gifts.clone(), installed.registry.clone()))?;
  registry.unregister(name, &crate::registry::Owner::App);
  if gifts.remove(name).is_some() {
    for engine in engines() {
      let _ = engine.enter(|_, ctx| crate::given::uninstall_one(&ctx, name));
    }
    registry.touch();
  }
  Ok(())
}

/// Opens an extension point.
pub(crate) fn open_point(name: &str) -> Result<(), Unavailable> {
  installed(|installed| installed.registry.open_point(name))
}

pub(crate) fn set_plugin_errors(errors: PluginErrors) -> Result<(), Unavailable> {
  installed(|installed| installed.on_plugin_error = Some(errors))
}

/// Tells the app that the plugin of engine `engine` failed; nothing for the app's own engine.
pub(crate) fn tell_plugin_error(engine: u32, why: &str) {
  if is_main(engine) {
    return;
  }
  let Some(name) = plugin_name(engine) else { return };
  let errors = installed(|installed| installed.on_plugin_error.clone()).ok().flatten();
  match errors {
    Some(errors) => errors(&name, why),
    None => tracing::error!(target: "lurq_js", "plugin {name}: {why}"),
  }
}

/// A JS component of engine `engine` was made.
pub(crate) fn component_made(engine: u32) {
  if let Some(engine) = engine_of(engine) {
    engine.components.set(engine.components.get() + 1);
  }
}

/// A JS component of engine `engine` was dropped: an unloaded plugin's engine goes with its last.
pub(crate) fn component_dropped(engine: u32) {
  let Some(found) = engine_of(engine) else { return };
  let left = found.components.get().saturating_sub(1);
  found.components.set(left);
  if left == 0 && found.plugin.as_ref().is_some_and(|plugin| plugin.unloading.get()) {
    drop_engine(engine);
  }
}

fn drop_engine(engine: u32) {
  let gone = installed(|installed| installed.others.remove(&engine)).ok().flatten();
  if let Some(gone) = gone {
    gone.shut_down();
  }
}

/// A module's name for `load_source`: the id, with `.tsx` where it names no kind of module.
fn source_name(id: &str) -> String {
  if [".tsx", ".ts", ".jsx", ".js", ".mts", ".mjs"]
    .iter()
    .any(|extension| id.ends_with(extension))
  {
    modules::normalize_name(id)
  } else {
    format!("{}.tsx", modules::normalize_name(id))
  }
}

/// Runs a module and what it imports: what `load` does.
fn import(engine: &Engine, name: &str) -> Result<(), String> {
  engine.enter(|_, ctx| {
    rquickjs::Module::import(&ctx, name)
      .and_then(|promise| promise.finish::<rquickjs::Object>())
      .map(drop)
      .map_err(|error| crate::errors::describe(&ctx, error))
  })
}

/// Loads a module while the app runs, as `module`: a file of the module folder (`path`), or `source` under the name
/// `path`. With a `plugin`, in an engine of its own; without, in the app's, trusted.
pub(crate) fn load(
  module: u64,
  path: &str,
  source: Option<String>,
  plugin: Option<crate::plugin::Plugin>,
) -> Result<(), String> {
  let Some(plugin) = plugin else {
    let engine = main_engine().map_err(|unavailable| unavailable.to_string())?;
    let name = match &source {
      Some(source) => {
        let name = source_name(path);
        engine.sources.add_source(&name, source.clone());
        name
      }
      None => modules::normalize_name(path),
    };
    let kept = Loaded {
      engine: None,
      path: path.to_owned(),
      source,
    };
    installed(|installed| installed.loaded.insert(module, kept)).map_err(|unavailable| unavailable.to_string())?;
    // A name of its own, so that a module loaded again runs again.
    return loading(module, || import(&engine, &format!("{name}?load={module}"))).inspect_err(|_| unload(module));
  };
  let (id, config, gifts, registry) = installed(|installed| {
    let id = installed.next_engine;
    installed.next_engine += 1;
    (
      id,
      installed.config.clone(),
      installed.gifts.clone(),
      installed.registry.clone(),
    )
  })
  .map_err(|unavailable| unavailable.to_string())?;
  let (dir, name, sources) = match source {
    Some(source) => {
      let name = source_name(path);
      (None, name.clone(), HashMap::from([(name, source)]))
    }
    None => {
      let file = std::path::Path::new(path);
      let file = match (&config.dir, file.is_absolute()) {
        (Some(dir), false) => dir.join(file),
        _ => file.to_path_buf(),
      };
      let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| format!("{path} names no file"))?;
      (file.parent().map(PathBuf::from), name, HashMap::new())
    }
  };
  registry.set_rules(
    id,
    crate::registry::Rules {
      prefix: format!("{}.", plugin.name),
      points: plugin.points.clone(),
    },
  );
  let visible: modules::Visible = Some(Rc::new(plugin.grants.clone()));
  let running = Rc::new(crate::plugin::Running::new(plugin));
  let setup = Setup {
    dir,
    sources,
    assets: HashMap::new(),
    bundle: None,
    visible,
    plugin: Some(running),
  };
  let engine =
    Rc::new(Engine::start(id, config, gifts, setup).map_err(|error| format!("QuickJS did not start: {error}"))?);
  installed(|installed| {
    installed.others.insert(id, engine.clone());
    installed.loaded.insert(
      module,
      Loaded {
        engine: Some(id),
        path: String::new(),
        source: None,
      },
    );
  })
  .map_err(|unavailable| unavailable.to_string())?;
  import(&engine, &name).inspect_err(|why| {
    tell_plugin_error(id, why);
    unload(module);
  })
}

/// Unloads what `load` loaded as `module`: what it registered goes (its components show their fallbacks); a plugin's
/// engine goes once none of its components is mounted, and with it its timers, its futures and its values.
pub(crate) fn unload(module: u64) {
  let Ok(Some(Loaded { engine, .. })) = installed(|installed| installed.loaded.remove(&module)) else {
    return;
  };
  let Some(registry) = registry() else { return };
  match engine {
    None => {
      registry.remove_owner(&crate::registry::Owner::Module(module));
      if let Some(main) = engine_of(MAIN) {
        main.scheduler.clear_module(module);
      }
    }
    Some(engine) => {
      registry.remove_owner(&crate::registry::Owner::Plugin(engine));
      let Some(found) = engine_of(engine) else { return };
      if let Some(plugin) = &found.plugin {
        plugin.unloading.set(true);
      }
      found.scheduler.clear();
      if found.components.get() == 0 {
        drop_engine(engine);
      }
    }
  }
}

/// The registry of the runtime installed on this thread.
pub(crate) fn registry() -> Option<Rc<crate::registry::Registry>> {
  INSTALLED.with(|installed| installed.borrow().as_ref().map(|installed| installed.registry.clone()))
}

/// The component at `name`, as the engine `viewer` sees it: what is registered there, or a Rust component the app
/// gives under that name.
pub(crate) fn lookup(viewer: u32, name: &str) -> Option<(u64, crate::registry::Entry)> {
  let registry = registry()?;
  if let Some(found) = registry.lookup(viewer, name) {
    return Some(found);
  }
  let gifts = INSTALLED.with(|installed| installed.borrow().as_ref().map(|installed| installed.gifts.clone()))?;
  let visible = engine_of(viewer).and_then(|engine| engine.visible.clone());
  gifts
    .get(name)
    .filter(|_| modules::sees(&visible, name))
    .and_then(|given| given.build)
    .map(|build| (0, crate::registry::Entry::Rust(build)))
}

/// The name of the plugin whose engine this is.
pub(crate) fn plugin_name(engine: u32) -> Option<String> {
  engine_of(engine).and_then(|engine| engine.plugin.as_ref().map(|plugin| plugin.name.clone()))
}

thread_local! {
  /// The module a `load` is running, while it runs: what it registers is its.
  static LOADING: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Who registers what JS of the engine `engine` registers now: its plugin, the module being loaded, or the app.
pub(crate) fn owner_of(engine: u32) -> crate::registry::Owner {
  if !is_main(engine) {
    return crate::registry::Owner::Plugin(engine);
  }
  match LOADING.with(Cell::get) {
    Some(module) => crate::registry::Owner::Module(module),
    None => crate::registry::Owner::App,
  }
}

/// Runs `f` as the module `module` loading.
pub(crate) fn loading<R>(module: u64, f: impl FnOnce() -> R) -> R {
  as_module(Some(module), f)
}

/// Runs `f` as the module `module`, or as none: what it registers and the timers it sets are the module's.
pub(crate) fn as_module<R>(module: Option<u64>, f: impl FnOnce() -> R) -> R {
  struct Restore(Option<u64>);
  impl Drop for Restore {
    fn drop(&mut self) {
      LOADING.with(|loading| loading.set(self.0));
    }
  }
  let _restore = Restore(LOADING.with(|loading| loading.replace(module)));
  f()
}

/// The module `load` ran whose JS runs now, if any.
pub(crate) fn current_module() -> Option<u64> {
  LOADING.with(Cell::get)
}

fn current_id() -> Option<u32> {
  ENTERED.with(|entered| entered.borrow().last().copied())
}

/// The engine running on this thread: the one JS runs in now, or else the app's if it started. What Rust code that
/// JS called reads its handles from.
pub(crate) fn running() -> Option<Rc<Engine>> {
  match current_id() {
    Some(id) => engine_of(id),
    None => engine_of(MAIN),
  }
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
