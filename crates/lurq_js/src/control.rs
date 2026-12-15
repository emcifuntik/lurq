//! What the app keeps of its runtime once installed (design/js-bindings.md §4.6): names given and taken away, extension
//! points opened, modules and plugins loaded and unloaded, while the app runs and from any thread.

use std::{
  fmt,
  sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
  },
  thread::ThreadId,
};

use lurq::{
  app::ctx::Timeout,
  dynamic::{arm, thread_timeout},
};

use crate::{
  JsClass, JsFunction, JsMethods, Plugin,
  given::Given,
  runtime::{self, Runtime},
};

type Command = Box<dyn FnOnce() + Send>;

struct Shared {
  ui: ThreadId,
  queue: Arc<Mutex<Vec<Command>>>,
  /// The UI thread's timeout that runs what other threads queued.
  wake: Timeout,
  next_module: AtomicU64,
}

/// The runtime an app installed ([`Runtime::install`]), kept to change what JS has while the app runs: give and take
/// away functions, objects, classes and components, open extension points, load and unload modules and plugins.
/// `Clone`, `Send` and `Sync`: a call from another thread is queued, done on the UI thread at its next turn, and wakes
/// its loop; on the UI thread it is done at once.
///
/// ```no_run
/// # let mut app = lurq::app::App::new();
/// # #[derive(Clone)] struct Db;
/// # #[lurq_js::methods] impl Db {}
/// let js = lurq_js::Runtime::new().modules("ui").install(&mut app);
/// js.object("db", Db);
/// js.extension_point("toolbar.button");
/// let notes = js.load("plugins/notes.tsx").expect("it loads");
/// js.unload(&notes);
/// ```
#[derive(Clone)]
pub struct JsRuntimeHandle(Arc<Shared>);

/// A module or a plugin [`load`](JsRuntimeHandle::load)ed while the app runs: what unloads it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JsModule(u64);

/// Why a module or a plugin did not load: what JS said, at the lines of its source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError(pub String);

impl fmt::Display for LoadError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

impl std::error::Error for LoadError {}

impl fmt::Debug for JsRuntimeHandle {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("JsRuntimeHandle").finish_non_exhaustive()
  }
}

thread_local! {
  /// What another thread queues JS for this UI thread with: a query's future, a link preview's fetch.
  static UI: std::cell::OnceCell<JsRuntimeHandle> = const { std::cell::OnceCell::new() };
}

/// The queue of this (UI) thread's JS, made the first time it is asked for, on it.
pub(crate) fn ui_queue() -> JsRuntimeHandle {
  UI.with(|ui| ui.get_or_init(JsRuntimeHandle::new).clone())
}

impl JsRuntimeHandle {
  /// Made by `install`, on the UI thread.
  pub(crate) fn new() -> Self {
    let queue: Arc<Mutex<Vec<Command>>> = Arc::default();
    let queued = queue.clone();
    let wake = thread_timeout(move || {
      let commands = std::mem::take(&mut *queued.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
      for command in commands {
        command();
      }
    });
    Self(Arc::new(Shared {
      ui: std::thread::current().id(),
      queue,
      wake,
      next_module: AtomicU64::new(1),
    }))
  }

  fn on_ui(&self) -> bool {
    std::thread::current().id() == self.0.ui
  }

  /// Does `command` on the UI thread at its next turn, wherever it is asked from (a query's future).
  pub(crate) fn run_on_ui(&self, command: impl FnOnce() + Send + 'static) {
    self
      .0
      .queue
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .push(Box::new(command));
    arm(&self.0.wake, std::time::Duration::ZERO);
  }

  /// Does `command` on the UI thread: at once there, at its next turn from another.
  fn run(&self, command: impl FnOnce() + Send + 'static) {
    if self.on_ui() {
      command();
    } else {
      self
        .0
        .queue
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(Box::new(command));
      arm(&self.0.wake, std::time::Duration::ZERO);
    }
  }

  fn give(&self, make: impl FnOnce() -> Given + Send + 'static) {
    self.run(move || {
      if let Err(unavailable) = runtime::give(make()) {
        tracing::warn!(target: "lurq_js", "nothing was given to JS: {unavailable}");
      }
    });
  }

  /// A Rust function JS imports from `"app"`, as [`Runtime::function`]; in place of what had its name. A module
  /// that imports it loads from now on.
  pub fn function<Args, F>(&self, name: impl Into<String>, f: F)
  where
    F: JsFunction<Args> + Send,
    Args: 'static,
  {
    let name = name.into();
    self.give(move || Runtime::function_given(name, f));
  }

  /// A Rust value JS imports from `"app"`, as [`Runtime::object`].
  pub fn object<T: JsMethods + Send>(&self, name: impl Into<String>, value: T) {
    let name = name.into();
    self.give(move || Given::object(name, value));
  }

  /// A Rust type JS makes instances of, as [`Runtime::class`].
  pub fn class<T: JsClass>(&self, name: impl Into<String>) {
    let name = name.into();
    self.give(move || Given::class::<T>(name));
  }

  /// A Rust component JS places by name, as [`Runtime::component`]: imported from `"app"`, and found by
  /// `<Dynamic name>`, `registry.component` and [`Js::named`](crate::Js::named).
  pub fn component<C>(&self, name: impl Into<String>)
  where
    C: lurq::app::component::Component,
    C::Props: crate::FromJs + Clone,
  {
    let name = name.into();
    self.give(move || Given::component::<C>(name));
  }

  /// Takes away what the app gave or registered under `name`: what JS holds of it throws `<name> was removed`, a
  /// component placed by it shows its fallback, and a module that imports it fails to load.
  pub fn unregister(&self, name: impl Into<String>) {
    let name = name.into();
    self.run(move || {
      if let Err(unavailable) = runtime::take_away(&name) {
        tracing::warn!(target: "lurq_js", "{name} was not taken away: {unavailable}");
      }
    });
  }

  /// Opens `name` to many owners: each module and plugin granted it adds a component with `register(name, ..)`, and
  /// `registry.list(name)` gives them all, in the order they came.
  pub fn extension_point(&self, name: impl Into<String>) {
    let name = name.into();
    self.run(move || {
      let _ = runtime::open_point(&name);
    });
  }

  /// What the app hears when a plugin fails: one of its components throws, a call into it passes its time limit or
  /// its memory, or it does not load. With the plugin's name and what went wrong; the app may unload it.
  pub fn on_plugin_error(&self, f: impl Fn(&str, &str) + Send + Sync + 'static) {
    let errors: runtime::PluginErrors = Arc::new(f);
    self.run(move || {
      let _ = runtime::set_plugin_errors(errors);
    });
  }

  fn load_any(&self, path: String, source: Option<String>, plugin: Option<Plugin>) -> Result<JsModule, LoadError> {
    let module = self.0.next_module.fetch_add(1, Ordering::Relaxed);
    if self.on_ui() {
      return runtime::load(module, &path, source, plugin)
        .map(|()| JsModule(module))
        .map_err(LoadError);
    }
    self.run(move || {
      if let Err(why) = runtime::load(module, &path, source, plugin) {
        tracing::error!(target: "lurq_js", "{path} did not load: {why}");
      }
    });
    Ok(JsModule(module))
  }

  /// Loads a module of the module folder while the app runs, trusted: in the app's engine, seeing what the app's own
  /// modules see. It runs once; what it registers is its, and goes when it is unloaded. Loading it again runs it
  /// again (hot reload is an unload and a load). From another thread it is queued, and what goes wrong is logged.
  pub fn load(&self, path: impl Into<String>) -> Result<JsModule, LoadError> {
    self.load_any(path.into(), None, None)
  }

  /// Loads code from anywhere, trusted, under the name `id` (`"acme.chart"`, compiled as TSX unless its extension says
  /// otherwise).
  pub fn load_source(&self, id: impl Into<String>, source: impl Into<String>) -> Result<JsModule, LoadError> {
    self.load_any(id.into(), Some(source.into()), None)
  }

  /// Loads a module as a plugin: in a QuickJS runtime of its own, seeing what `plugin` grants and kept within its
  /// limits. Its own folder is the module's; a relative path is from the app's module folder.
  pub fn load_with(&self, path: impl Into<String>, plugin: Plugin) -> Result<JsModule, LoadError> {
    self.load_any(path.into(), None, Some(plugin))
  }

  /// Loads code from anywhere as a plugin, under the name `id`.
  pub fn load_source_with(
    &self,
    id: impl Into<String>,
    source: impl Into<String>,
    plugin: Plugin,
  ) -> Result<JsModule, LoadError> {
    self.load_any(id.into(), Some(source.into()), Some(plugin))
  }

  /// Unloads a module or a plugin: what it registered goes, its components show their fallbacks and are unmounted
  /// (their `onUnmounted` runs). A plugin's engine goes with its last component: its timers, its futures and every
  /// value of it.
  pub fn unload(&self, module: &JsModule) {
    let module = module.0;
    self.run(move || runtime::unload(module));
  }
}
