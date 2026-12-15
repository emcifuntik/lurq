//! What runs JS later: the timer globals (`setTimeout`, `setInterval`), `requestAnimationFrame`, and what other
//! threads and Rust futures hand back to the UI thread (design/js-bindings.md §3.6).
//!
//! They belong to no component, so they run on a timeout and a frame callback of the UI thread's own
//! (`lurq::dynamic::thread_timeout`, `thread_frame`), which every window's tree runs whether or not a JS component
//! is mounted. The timeout is armed for the earliest timer, or at once for work another thread handed over; the frame
//! callback runs while a frame is asked for.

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
  dynamic::{arm, thread_frame, thread_timeout, timer_now},
  time::Instant,
};

use crate::{handles::Handle, owner::Owner, runtime};

/// Work another thread hands to the UI thread: it runs there, with the engine.
pub(crate) type Job = Box<dyn FnOnce() + Send>;

/// A Rust future JS waits for: polled on the UI thread. What it ends with is settled into JS by `settle`.
pub(crate) type Task = Pin<Box<dyn Future<Output = ()>>>;

/// What every thread reaches: the jobs to run, and the UI thread's timeout and frame callback that run them.
pub(crate) struct Inbox {
  jobs: Mutex<Vec<Job>>,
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
    arm(&self.timeout, Duration::ZERO);
  }
}

struct TimerEntry {
  callback: Handle,
  /// An interval's period; `None` for a timeout.
  every: Option<Duration>,
  arguments: Vec<Handle>,
  /// The component whose JS set it.
  owner: Option<Owner>,
  /// The module `load` ran that set it: it goes when the module is unloaded.
  module: Option<u64>,
}

/// A frame asked for: its id, its callback, the component and the module whose JS asked.
type Frame = (u64, Handle, Option<Owner>, Option<u64>);

/// The scheduler of one engine, made on the UI thread.
pub(crate) struct Scheduler {
  pub(crate) inbox: Arc<Inbox>,
  timers: RefCell<BTreeMap<(Instant, u64), TimerEntry>>,
  /// When each timer fires, by its id: what `clearTimeout` finds it by.
  deadlines: RefCell<HashMap<u64, Instant>>,
  next_timer: Cell<u64>,
  /// What the timeout is armed for: the earliest timer when it was.
  armed_for: Cell<Option<Instant>>,
  frames: RefCell<Vec<Frame>>,
  next_frame: Cell<u64>,
  tasks: RefCell<HashMap<u64, Task>>,
  next_task: Cell<u64>,
  /// The engine it is of.
  engine: u32,
}

impl Scheduler {
  /// The scheduler of the engine `engine`: what its timeout and frame run.
  pub(crate) fn new(engine: u32) -> Self {
    let frame = thread_frame(move |_| frame(engine));
    // It runs once a frame is asked for.
    frame.cancel();
    Self {
      inbox: Arc::new(Inbox {
        jobs: Mutex::default(),
        timeout: thread_timeout(move || turn(engine)),
        frame,
      }),
      timers: RefCell::default(),
      deadlines: RefCell::default(),
      next_timer: Cell::default(),
      armed_for: Cell::default(),
      frames: RefCell::default(),
      next_frame: Cell::default(),
      tasks: RefCell::default(),
      next_task: Cell::default(),
      engine,
    }
  }

  pub(crate) fn set_timer(&self, callback: Handle, delay: Duration, every: bool, arguments: Vec<Handle>) -> u64 {
    let id = self.next_timer.get() + 1;
    self.next_timer.set(id);
    let at = timer_now() + delay;
    self.timers.borrow_mut().insert(
      (at, id),
      TimerEntry {
        callback,
        every: every.then_some(delay),
        arguments,
        owner: crate::owner::current(),
        module: runtime::current_module(),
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

  /// Arms the timeout for the earliest timer, or for nothing.
  fn rearm(&self) {
    let earliest = self.timers.borrow().keys().next().map(|(at, _)| *at);
    self.armed_for.set(earliest);
    match earliest {
      Some(at) => arm(&self.inbox.timeout, at.saturating_duration_since(timer_now())),
      // Work another thread handed over keeps it armed.
      None if lock(&self.inbox.jobs).is_empty() => self.inbox.timeout.cancel(),
      None => {}
    }
  }

  pub(crate) fn request_frame(&self, callback: Handle) -> u64 {
    let id = self.next_frame.get() + 1;
    self.next_frame.set(id);
    self
      .frames
      .borrow_mut()
      .push((id, callback, crate::owner::current(), runtime::current_module()));
    self.inbox.frame.start();
    id
  }

  pub(crate) fn cancel_frame(&self, id: u64) {
    self.frames.borrow_mut().retain(|(frame, ..)| *frame != id);
  }

  /// Drops the timers and frames the module `module` set: what goes when it is unloaded.
  pub(crate) fn clear_module(&self, module: u64) {
    let gone: Vec<(Instant, u64)> = self
      .timers
      .borrow()
      .iter()
      .filter(|(_, entry)| entry.module == Some(module))
      .map(|(key, _)| *key)
      .collect();
    for key in gone {
      self.timers.borrow_mut().remove(&key);
      self.deadlines.borrow_mut().remove(&key.1);
    }
    self.frames.borrow_mut().retain(|(.., set_by)| *set_by != Some(module));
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
      engine: self.engine,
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
  engine: u32,
  inbox: std::sync::Weak<Inbox>,
}

impl Wake for TaskWaker {
  fn wake(self: Arc<Self>) {
    self.wake_by_ref();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    let (id, engine) = (self.id, self.engine);
    if let Some(inbox) = self.inbox.upgrade() {
      inbox.post(Box::new(move || {
        if let Some(engine) = runtime::engine_of(engine) {
          engine.scheduler.poll(id);
        }
      }));
    }
  }
}

/// The timeout fired: run what other threads handed over, then the timers that are due, and arm again.
fn turn(id: u32) {
  let Some(engine) = runtime::engine_of(id) else {
    return;
  };
  let scheduler = &engine.scheduler;
  let jobs = std::mem::take(&mut *lock(&scheduler.inbox.jobs));
  // In the engine: what a job runs of JS is this engine's.
  let _ = runtime::with_engine(id, |_, _| {
    for job in jobs {
      job();
    }
  });
  // On lurq's timer clock: the one a test drives.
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
      owner,
      module,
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
          owner: owner.clone(),
          module,
        },
      );
    }
    // As the module that set it: a timer it sets is its too.
    runtime::as_module(module, || {
      crate::globals::call_logged("a timer", &callback, &arguments, owner.as_ref())
    });
  }
  scheduler.rearm();
}

/// The frame callback ran: the frame's callbacks run, each once. Answers whether the next frame is wanted.
fn frame(id: u32) -> bool {
  let Some(engine) = runtime::engine_of(id) else {
    return false;
  };
  let frames = std::mem::take(&mut *engine.scheduler.frames.borrow_mut());
  if frames.is_empty() {
    return false;
  }
  for (_, callback, owner, module) in frames {
    runtime::as_module(module, || {
      crate::globals::call_with_now("requestAnimationFrame", &callback, owner.as_ref())
    });
  }
  !engine.scheduler.frames.borrow().is_empty()
}
