use std::sync::{
  Arc, Weak,
  atomic::{AtomicBool, AtomicUsize, Ordering},
};

use parking_lot::Mutex;

use crate::core::{notify::NotifyLoop, tracking};

static NEXT_EFFECT_ID: AtomicUsize = AtomicUsize::new(1);

/// Runs a closure now and again whenever a signal it read changes.
///
/// The closure may write the signals it reads. A write that lands while the
/// effect is running, including its own, schedules exactly one more run after
/// the current one instead of re-entering it; an effect that re-triggers itself
/// on 100 consecutive runs panics instead of looping forever.
pub struct Effect {
  id: usize,
  _subscriptions: Arc<Mutex<Vec<Box<dyn Send + Sync>>>>,
  alive: Arc<AtomicBool>,
}

impl Effect {
  pub fn new(f: impl Fn() + Send + Sync + 'static) -> Self {
    let id = NEXT_EFFECT_ID.fetch_add(1, Ordering::Relaxed);
    let subscriptions: Arc<Mutex<Vec<Box<dyn Send + Sync>>>> = Arc::new(Mutex::new(Vec::new()));
    let alive = Arc::new(AtomicBool::new(true));
    let compute = Arc::new(f);
    let subs_clone = subscriptions.clone();
    let alive_clone = alive.clone();

    let self_ref: Arc<Mutex<Weak<dyn Fn() + Send + Sync>>> = Arc::new(Mutex::new(Weak::<fn()>::new()));

    let self_ref_clone = self_ref.clone();
    let runs = NotifyLoop::default();
    let rerun: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
      runs.run("effect", id, || {
        if !alive_clone.load(Ordering::Relaxed) {
          return;
        }
        let mut subs = subs_clone.lock();
        subs.clear();

        tracking::start_tracking();
        compute();
        let deps = tracking::stop_tracking();
        if !alive_clone.load(Ordering::Relaxed) {
          // Dropped while it ran: it subscribes to nothing again.
          return;
        }

        let strong = self_ref_clone.lock().upgrade();
        if let Some(rerun_arc) = strong {
          for entry in deps {
            let guard = (entry.subscribe_fn)(rerun_arc.clone());
            subs.push(guard);
          }
        }
      });
    });

    *self_ref.lock() = Arc::downgrade(&rerun);
    rerun();

    Self {
      id,
      _subscriptions: subscriptions,
      alive,
    }
  }

  pub fn id(&self) -> usize {
    self.id
  }
}

impl Drop for Effect {
  fn drop(&mut self) {
    self.alive.store(false, Ordering::Relaxed);
    // The subscriptions hold the rerun, which holds the closure, which may hold the signals it reads, and they hold
    // the subscriptions: a cycle no `Arc` breaks. Unsubscribing breaks it. A run in progress holds the lock and is
    // dropping the effect from inside itself; it clears and resubscribes nothing once it sees `alive` false.
    if let Some(mut subscriptions) = self._subscriptions.try_lock() {
      subscriptions.clear();
    }
  }
}
