//! What Rust holds of a JS value: a handle into a table its runtime owns (design/js-bindings.md §3.1).
//!
//! QuickJS values are not `Send`, and lurq asks for `Send + Sync` of components, props and handlers. A [`Handle`] is
//! both: it is an id, and reading it means asking the runtime of the thread for the value. A `Handle` dropped anywhere
//! puts its id in its runtime's queue, and the runtime frees the value at its next turn on its thread.
//!
//! A thread can run more than one engine (the app's, and a plugin's each): a handle names the engine its value is in,
//! and is read in that engine alone.

use std::{
  cell::{Cell, RefCell},
  collections::HashMap,
  sync::{Arc, Mutex},
};

use rquickjs::{Ctx, Persistent, Value};

/// The ids of a runtime's handles dropped since its last turn. Each runtime has its own: ids of two runtimes are not
/// the same handles.
pub(crate) type Freed = Arc<Mutex<Vec<u64>>>;

#[derive(Clone, Debug)]
pub(crate) struct Handle(Arc<RefInner>);

#[derive(Debug)]
struct RefInner {
  id: u64,
  engine: u32,
  freed: Freed,
}

impl Drop for RefInner {
  fn drop(&mut self) {
    if let Ok(mut freed) = self.freed.lock() {
      freed.push(self.id);
    }
  }
}

impl Handle {
  pub(crate) fn id(&self) -> u64 {
    self.0.id
  }

  /// The engine its value is in.
  pub(crate) fn engine(&self) -> u32 {
    self.0.engine
  }
}

pub(crate) struct Handles {
  engine: u32,
  table: RefCell<HashMap<u64, Persistent<Value<'static>>>>,
  next: Cell<u64>,
  freed: Freed,
}

impl Handles {
  pub(crate) fn new(engine: u32) -> Self {
    Self {
      engine,
      table: RefCell::default(),
      next: Cell::default(),
      freed: Freed::default(),
    }
  }

  pub(crate) fn save(&self, value: Value<'_>) -> Handle {
    let id = self.next.get() + 1;
    self.next.set(id);
    let ctx = value.ctx().clone();
    self.table.borrow_mut().insert(id, Persistent::save(&ctx, value));
    Handle(Arc::new(RefInner {
      id,
      engine: self.engine,
      freed: self.freed.clone(),
    }))
  }

  pub(crate) fn get<'js>(&self, ctx: &Ctx<'js>, handle: &Handle) -> Value<'js> {
    if handle.engine() != self.engine {
      // A value of another engine is not this one's: nothing of one runtime reaches another.
      return Value::new_undefined(ctx.clone());
    }
    let persistent = self.table.borrow().get(&handle.id()).cloned();
    persistent
      .and_then(|persistent| persistent.restore(ctx).ok())
      .unwrap_or_else(|| Value::new_undefined(ctx.clone()))
  }

  /// Frees the values whose handles were dropped since the last turn. Freeing one can free more (a JS object that
  /// held a Rust signal of a JS value drops the signal, and its handle), so it goes on until none is left.
  pub(crate) fn collect(&self) {
    loop {
      let freed = std::mem::take(&mut *self.freed.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
      if freed.is_empty() {
        return;
      }
      let removed: Vec<_> = {
        let mut table = self.table.borrow_mut();
        freed.iter().filter_map(|id| table.remove(id)).collect()
      };
      // Dropped outside the borrow: a finalizer they run may drop handles of its own.
      drop(removed);
    }
  }

  pub(crate) fn live(&self) -> usize {
    self.table.borrow().len()
  }

  /// Every value, freed before the runtime is: a `Persistent` that outlives its runtime aborts the process.
  pub(crate) fn clear(&self) {
    self.table.borrow_mut().clear();
  }
}
