//! Plugins: code the app loads while it runs, isolated from the app and from each other (design/js-bindings.md §4.6).
//!
//! A plugin runs in a QuickJS runtime of its own: its globals, its modules and its heap are its own, with the limits
//! it was given. What it sees of `"app"` is what it was granted; of the registry, its own names (`<plugin>.*`) and the
//! extension points it was granted; `fetch` only to its hosts. What crosses to the rest is what crosses any boundary
//! here: data copied, lurq signals, components by name, and the Rust functions and objects granted.

use std::{
  cell::Cell,
  collections::HashSet,
  rc::Rc,
  time::{Duration, Instant},
};

/// What a plugin is let reach, and its limits: given to [`JsRuntimeHandle::load_with`](crate::JsRuntimeHandle).
///
/// ```no_run
/// # use std::time::Duration;
/// lurq_js::Plugin::new("acme")
///   .grant("db")                          // what of "app" it may import
///   .grant_extension_point("toolbar.button")
///   .fetch(["api.acme.com"])               // the hosts it may fetch from; none by default
///   .memory_limit(16 << 20)
///   .time_limit(Duration::from_millis(50)); // for each call into it: a render, a handler, a timer
/// ```
#[derive(Clone, Debug)]
pub struct Plugin {
  pub(crate) name: String,
  pub(crate) grants: HashSet<String>,
  pub(crate) points: HashSet<String>,
  pub(crate) contexts: HashSet<String>,
  pub(crate) fetch: Option<Vec<String>>,
  pub(crate) memory_limit: Option<usize>,
  pub(crate) time_limit: Option<Duration>,
}

impl Plugin {
  /// A plugin named `name`: what it registers is under `name.`, and errors name it.
  pub fn new(name: impl Into<String>) -> Self {
    Self {
      name: name.into(),
      grants: HashSet::new(),
      points: HashSet::new(),
      contexts: HashSet::new(),
      fetch: None,
      memory_limit: None,
      time_limit: None,
    }
  }

  /// Lets it import `name` from `"app"`: a function, an object, a class or a Rust component the app gives. It runs
  /// with the app's rights: granting it is the app's choice.
  pub fn grant(mut self, name: impl Into<String>) -> Self {
    self.grants.insert(name.into());
    self
  }

  /// [`grant`](Self::grant), said of a function.
  pub fn grant_function(self, name: impl Into<String>) -> Self {
    self.grant(name)
  }

  /// [`grant`](Self::grant), said of an object.
  pub fn grant_object(self, name: impl Into<String>) -> Self {
    self.grant(name)
  }

  /// [`grant`](Self::grant), said of a class.
  pub fn grant_class(self, name: impl Into<String>) -> Self {
    self.grant(name)
  }

  /// [`grant`](Self::grant), said of a Rust component.
  pub fn grant_component(self, name: impl Into<String>) -> Self {
    self.grant(name)
  }

  /// Lets it add to the extension point `name` the app opened, and list it.
  pub fn grant_extension_point(mut self, name: impl Into<String>) -> Self {
    self.points.insert(name.into());
    self
  }

  /// Lets it read the context `name` the app gave JS (`Runtime::context`).
  pub fn grant_context(mut self, name: impl Into<String>) -> Self {
    self.contexts.insert(name.into());
    self
  }

  /// The hosts it may `fetch` from (`"api.acme.com"`); without, it has no `fetch`. Needs `lurq_js`'s feature `fetch`.
  pub fn fetch<S: Into<String>>(mut self, hosts: impl IntoIterator<Item = S>) -> Self {
    self.fetch = Some(hosts.into_iter().map(Into::into).collect());
    self
  }

  /// How much its heap may hold, in bytes: past it an allocation fails and throws in the plugin.
  pub fn memory_limit(mut self, bytes: usize) -> Self {
    self.memory_limit = Some(bytes);
    self
  }

  /// How long one call into it may run: past it the call is stopped and throws.
  pub fn time_limit(mut self, limit: Duration) -> Self {
    self.time_limit = Some(limit);
    self
  }
}

/// A plugin, loaded: its engine is the plugin's.
pub(crate) struct Running {
  pub(crate) name: String,
  pub(crate) plugin: Plugin,
  /// When the call running in it now must end, while one runs under a time limit.
  pub(crate) deadline: Rc<Cell<Option<Instant>>>,
  /// It was unloaded: its engine goes once none of its components is mounted.
  pub(crate) unloading: Cell<bool>,
}

impl Running {
  pub(crate) fn new(plugin: Plugin) -> Self {
    Self {
      name: plugin.name.clone(),
      plugin,
      deadline: Rc::default(),
      unloading: Cell::new(false),
    }
  }
}
