//! Which JS component the JS that runs later belongs to: a handler, an effect, a timer, a frame callback. What it
//! throws is logged; in a development build it is shown as what a render throws is (design/js-bindings.md §3.8): to
//! the `ErrorBoundary` above the component, or in the error box in its place.
//!
//! The owner is the component whose `create` or render made the function, or whose handler, effect or timer was
//! running when JS set a timer. A promise's continuation has none: it runs when the job queue is drained.

use std::{
  cell::RefCell,
  sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
  },
};

use lurq::core::Signal;

use crate::native::Boundary;

/// A JS component, as what runs later on its behalf holds it.
#[derive(Clone)]
pub(crate) struct Owner(Arc<Inner>);

struct Inner {
  place: Mutex<String>,
  /// What a handler, an effect or a timer of the component threw, shown in its place; read by its render.
  failed: Signal<Option<String>>,
  boundary: Option<Boundary>,
  mounted: AtomicBool,
  /// The engine its component runs in: a plugin's failure is told to the app.
  engine: u32,
}

thread_local! {
  static CURRENT: RefCell<Option<Owner>> = const { RefCell::new(None) };
}

impl Owner {
  pub(crate) fn new(place: String, failed: Signal<Option<String>>, boundary: Option<Boundary>, engine: u32) -> Self {
    Self(Arc::new(Inner {
      place: Mutex::new(place),
      failed,
      boundary,
      mounted: AtomicBool::new(true),
      engine,
    }))
  }

  pub(crate) fn set_place(&self, place: String) {
    *self.0.place.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = place;
  }

  fn place(&self) -> String {
    self
      .0
      .place
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .clone()
  }

  /// What a handler, an effect or a timer threw, for the component's render to show: `None` until one throws.
  pub(crate) fn failed(&self) -> Option<String> {
    self.0.failed.get()
  }

  /// Its component is gone: nothing is shown for it any more.
  pub(crate) fn unmounted(&self) {
    self.0.mounted.store(false, Ordering::Relaxed);
  }

  /// Shows `why` as what the component's render threw is shown.
  #[cfg_attr(not(debug_assertions), allow(dead_code))]
  fn show(&self, why: &str) {
    if !self.0.mounted.load(Ordering::Relaxed) {
      return;
    }
    let place = self.place();
    if let Some(boundary) = &self.0.boundary
      && boundary.catch(&place, why)
    {
      return;
    }
    self.0.failed.set(Some(why.to_owned()));
  }
}

/// The component the JS running now belongs to.
pub(crate) fn current() -> Option<Owner> {
  CURRENT.with(|current| current.borrow().clone())
}

/// Runs `f` with `owner` as the component the JS it runs belongs to.
pub(crate) fn within<R>(owner: Option<&Owner>, f: impl FnOnce() -> R) -> R {
  struct Restore(Option<Owner>);
  impl Drop for Restore {
    fn drop(&mut self) {
      let previous = self.0.take();
      CURRENT.with(|current| *current.borrow_mut() = previous);
    }
  }
  let _restore = Restore(CURRENT.with(|current| current.replace(owner.cloned())));
  f()
}

/// Tells that `what` (`"a handler"`, `"a timer"`) threw `why`: logged, and in a development build shown for its
/// owner.
pub(crate) fn threw(owner: Option<&Owner>, what: &str, why: &str) {
  match owner {
    Some(owner) => {
      tracing::error!(target: "lurq_js", "{}: {what} threw: {why}", owner.place());
      crate::runtime::tell_plugin_error(owner.0.engine, &format!("{}: {what} threw: {why}", owner.place()));
    }
    None => tracing::error!(target: "lurq_js", "{what} threw: {why}"),
  }
  #[cfg(debug_assertions)]
  if let Some(owner) = owner {
    owner.show(why);
  }
}
