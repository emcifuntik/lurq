//! Counts of what is still alive, by the thread it was made on: a test of what a component keeps counts them
//! before a window and after it is gone. Only in a build with debug assertions.

use std::{
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  thread::LocalKey,
};

/// The count of one kind of thing, kept by each thread that makes them.
pub(crate) type MadeHere = LocalKey<Arc<AtomicUsize>>;

/// How many of the things counted by `made_here` that were made on this thread are alive.
pub(crate) fn alive(made_here: &'static MadeHere) -> usize {
  made_here.with(|count| count.load(Ordering::Relaxed))
}

/// Counted alive from when the thing that holds it is made to when it is dropped, on whichever thread drops it.
pub(crate) struct Live(Arc<AtomicUsize>);

impl Live {
  pub(crate) fn new(made_here: &'static MadeHere) -> Self {
    let count = made_here.try_with(Arc::clone).unwrap_or_default();
    count.fetch_add(1, Ordering::Relaxed);
    Self(count)
  }
}

impl Drop for Live {
  fn drop(&mut self) {
    self.0.fetch_sub(1, Ordering::Relaxed);
  }
}
