//! What runs JS later: the timer globals (`setTimeout`, `setInterval`), `requestAnimationFrame`, and what other
//! threads and Rust futures hand back to the UI thread (design/js-bindings.md §3.6).
//!
//! lurq's timers and frame callbacks belong to components. The runtime's own are not tied to one, so they are driven
//! through a pump: a timeout and a frame callback that each JS component placed from Rust makes in its `create`. The
//! scheduler arms every pump for its earliest timer, and starts their frame callbacks while a frame is asked for; the
//! first pump that fires does the work, the rest find nothing to do. With no JS component mounted nothing fires: what
//! is waiting runs when one is mounted again.

use std::{
  cell::{Cell, RefCell},
  collections::{BTreeMap, HashMap},
  future::Future,
  pin::Pin,
  sync::{Arc, Mutex, MutexGuard},
  task::{Context as TaskContext, Wake, Waker},
  time::Duration,
};

use lurq::{
  app::ctx::{FrameCallback, Timeout},
  dynamic::{arm, timer_now},
  time::Instant,
};

use crate::{handles::JsRef, runtime};

/// Work another thread hands to the UI thread: it runs there, with the engine.
pub(crate) type Job = Box<dyn FnOnce() + Send>;

/// A Rust future JS waits for: polled on the UI thread. What it ends with is settled into JS by `settle`.
pub(crate) type Task = Pin<Box<dyn Future<Output = ()>>>;

/// What every thread reaches: the jobs to run and the pumps that wake the UI thread for them.
#[derive(Default)]
pub(crate) struct Inbox {
  jobs: Mutex<Vec<Job>>,
  pumps: Mutex<Vec<Pump>>,
}

struct Pump {
  id: u64,
  timeout: Timeout,
  frame: FrameCallback,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
  mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Inbox {
  /// Runs `job` on the UI thread at its next turn, from any thread.
  pub(crate) fn post(&self, job: Job) {
    lock(&self.jobs).push(job);
    self.arm(Duration::ZERO);
  }

  fn arm(&self, after: Duration) {
    for pump in lock(&self.pumps).iter() {
      arm(&pump.timeout, after);
    }
  }

  fn start_frames(&self) {
    for pump in lock(&self.pumps).iter() {
      pump.frame.start();
    }
  }
}

/// A pump of a component: removed from the scheduler when the component is dropped.
pub(crate) struct PumpGuard {
  id: u64,
  inbox: Arc<Inbox>,
}

impl Drop for PumpGuard {
  fn drop(&mut self) {
    let removed: Vec<Pump> = {
      let mut pumps = lock(&self.inbox.pumps);
      let (gone, kept) = pumps.drain(..).partition(|pump| pump.id == self.id);
      *pumps = kept;
      gone
    };
    for pump in removed {
      pump.timeout.cancel();
      pump.frame.cancel();
    }
  }
}

struct TimerEntry {
  callback: JsRef,
  /// An interval's period; `None` for a timeout.
  every: Option<Duration>,
  arguments: Vec<JsRef>,
}

/// The scheduler of one engine.
#[derive(Default)]
pub(crate) struct Scheduler {
  pub(crate) inbox: Arc<Inbox>,
  timers: RefCell<BTreeMap<(Instant, u64), TimerEntry>>,
  /// When each timer fires, by its id: what `clearTimeout` finds it by.
  deadlines: RefCell<HashMap<u64, Instant>>,
  next_timer: Cell<u64>,
  /// What the pumps are armed for: the earliest timer when they were.
  armed_for: Cell<Option<Instant>>,
  frames: RefCell<Vec<(u64, JsRef)>>,
  next_frame: Cell<u64>,
  tasks: RefCell<HashMap<u64, Task>>,
  next_task: Cell<u64>,
  next_pump: Cell<u64>,
}

impl Scheduler {
  /// The pump of a JS component placed from Rust, from what its lurq `Ctx` made in `create`.
  pub(crate) fn pump(&self, timeout: Timeout, frame: FrameCallback) -> PumpGuard {
    frame.cancel();
    let id = self.next_pump.get() + 1;
    self.next_pump.set(id);
    lock(&self.inbox.pumps).push(Pump { id, timeout, frame });
    let guard = PumpGuard {
      id,
      inbox: self.inbox.clone(),
    };
    // What waited for a pump runs now.
    self.armed_for.set(None);
    if !lock(&self.inbox.jobs).is_empty() {
      self.inbox.arm(Duration::ZERO);
    } else {
      self.rearm();
    }
    if !self.frames.borrow().is_empty() {
      self.inbox.start_frames();
    }
    guard
  }

  pub(crate) fn set_timer(&self, callback: JsRef, delay: Duration, every: bool, arguments: Vec<JsRef>) -> u64 {
    let id = self.next_timer.get() + 1;
    self.next_timer.set(id);
    let at = timer_now() + delay;
    self.timers.borrow_mut().insert(
      (at, id),
      TimerEntry {
        callback,
        every: every.then_some(delay),
        arguments,
      },
    );
    self.deadlines.borrow_mut().insert(id, at);
    if self.armed_for.get().is_none_or(|armed| at < armed) {
      self.rearm();
    }
    id
  }

  pub(crate) fn clear_timer(&self, id: u64) {
    if let Some(at) = self.deadlines.borrow_mut().remove(&id) {
      self.timers.borrow_mut().remove(&(at, id));
    }
  }

  /// Arms the pumps for the earliest timer, or for nothing.
  fn rearm(&self) {
    let earliest = self.timers.borrow().keys().next().map(|(at, _)| *at);
    self.armed_for.set(earliest);
    if let Some(at) = earliest {
      self.inbox.arm(at.saturating_duration_since(timer_now()));
    }
  }

  pub(crate) fn request_frame(&self, callback: JsRef) -> u64 {
    let id = self.next_frame.get() + 1;
    self.next_frame.set(id);
    let first = self.frames.borrow().is_empty();
    self.frames.borrow_mut().push((id, callback));
    if first {
      self.inbox.start_frames();
    }
    id
  }

  pub(crate) fn cancel_frame(&self, id: u64) {
    self.frames.borrow_mut().retain(|(frame, _)| *frame != id);
  }

  /// Runs a Rust future on the UI thread, polled whenever it is woken.
  pub(crate) fn spawn(&self, task: Task) {
    let id = self.next_task.get() + 1;
    self.next_task.set(id);
    self.tasks.borrow_mut().insert(id, task);
    self.poll(id);
  }

  fn poll(&self, id: u64) {
    let Some(mut task) = self.tasks.borrow_mut().remove(&id) else {
      return;
    };
    let waker = Waker::from(Arc::new(TaskWaker {
      id,
      inbox: Arc::downgrade(&self.inbox),
    }));
    let mut cx = TaskContext::from_waker(&waker);
    if task.as_mut().poll(&mut cx).is_pending() {
      self.tasks.borrow_mut().insert(id, task);
    }
  }

  /// Drops every timer, frame and task: what they hold of JS goes before the runtime does.
  pub(crate) fn clear(&self) {
    self.timers.borrow_mut().clear();
    self.deadlines.borrow_mut().clear();
    self.frames.borrow_mut().clear();
    let tasks = std::mem::take(&mut *self.tasks.borrow_mut());
    drop(tasks);
    let jobs = std::mem::take(&mut *lock(&self.inbox.jobs));
    drop(jobs);
  }
}

struct TaskWaker {
  id: u64,
  inbox: std::sync::Weak<Inbox>,
}

impl Wake for TaskWaker {
  fn wake(self: Arc<Self>) {
    self.wake_by_ref();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    let id = self.id;
    if let Some(inbox) = self.inbox.upgrade() {
      inbox.post(Box::new(move || {
        if let Some(engine) = runtime::running() {
          engine.scheduler.poll(id);
        }
      }));
    }
  }
}

/// A pump's timeout fired: run what other threads handed over, then the timers that are due, and arm again.
pub(crate) fn turn() {
  let Some(engine) = runtime::running() else {
    return;
  };
  let scheduler = &engine.scheduler;
  let jobs = std::mem::take(&mut *lock(&scheduler.inbox.jobs));
  for job in jobs {
    job();
  }
  // On lurq's timer clock: the one a test drives, as it drives the pumps.
  let now = timer_now();
  scheduler.armed_for.set(None);
  loop {
    let due = {
      let mut timers = scheduler.timers.borrow_mut();
      let first = timers.keys().next().copied().filter(|(at, _)| *at <= now);
      first.and_then(|key| timers.remove(&key).map(|entry| (key, entry)))
    };
    let Some(((at, id), entry)) = due else { break };
    scheduler.deadlines.borrow_mut().remove(&id);
    let TimerEntry {
      callback,
      every,
      arguments,
    } = entry;
    if let Some(every) = every {
      // Before it runs, so that it can clear itself. A late interval skips what it missed.
      let period = every.max(Duration::from_millis(1));
      let next = if at + period > now { at + period } else { now + period };
      scheduler.deadlines.borrow_mut().insert(id, next);
      scheduler.timers.borrow_mut().insert(
        (next, id),
        TimerEntry {
          callback: callback.clone(),
          every: Some(every),
          arguments: arguments.clone(),
        },
      );
    }
    crate::globals::call_logged("a timer", &callback, &arguments);
  }
  scheduler.rearm();
}

/// A pump's frame callback ran: the frame's callbacks run, each once. Answers whether the next frame is wanted.
pub(crate) fn frame() -> bool {
  let Some(engine) = runtime::running() else {
    return false;
  };
  let frames = std::mem::take(&mut *engine.scheduler.frames.borrow_mut());
  if frames.is_empty() {
    return false;
  }
  for (_, callback) in frames {
    crate::globals::call_with_now("requestAnimationFrame", &callback);
  }
  !engine.scheduler.frames.borrow().is_empty()
}
