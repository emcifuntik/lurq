use std::{
  any::Any,
  cell::{Cell, RefCell},
  collections::HashMap,
  marker::PhantomData,
  rc::Rc,
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral;
use windows::{
  System::{DispatcherQueue, DispatcherQueueHandler},
  core::Result,
};

use crate::{OnRequest, Reply, Request, pending::ON_THE_BROWSERS_THREAD};

type Answered<T> = Box<dyn FnOnce(Option<T>)>;

struct OfPage {
  page: u64,
  value: Box<dyn Any>,
  /// What is to be done with it where its page is over.
  refuse: fn(Box<dyn Any>),
  /// Since when, where the page stands still until it is answered.
  holds: Option<Instant>,
}

thread_local! {
  static KEPT: RefCell<HashMap<u64, OfPage>> = RefCell::default();
  static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// A value that stays on the browser's thread, held from any.
pub(super) struct Kept<T: 'static> {
  id: Option<u64>,
  queue: DispatcherQueue,
  kind: PhantomData<fn() -> T>,
}

impl<T: 'static> Kept<T> {
  pub(super) fn new(page: u64, value: T) -> Result<Self> {
    Self::refused_by(page, value, drop, false)
  }

  fn refused_by(page: u64, value: T, refuse: fn(Box<dyn Any>), holds: bool) -> Result<Self> {
    let queue = DispatcherQueue::GetForCurrentThread()?;
    let id = NEXT.replace(NEXT.get() + 1);
    let value = Box::new(value);
    KEPT.with_borrow_mut(|kept| {
      kept.insert(
        id,
        OfPage {
          page,
          value,
          refuse,
          holds: holds.then(Instant::now),
        },
      )
    });
    Ok(Self {
      id: Some(id),
      queue,
      kind: PhantomData,
    })
  }

  /// `None` on any other thread.
  pub(super) fn take(mut self) -> Option<T> {
    let kept = KEPT.with_borrow_mut(|kept| kept.remove(&self.id.take()?))?;
    kept.value.downcast().ok().map(|value| *value)
  }
}

impl<T: 'static> Drop for Kept<T> {
  fn drop(&mut self) {
    let Some(id) = self.id.take() else { return };
    let forget = move || drop(KEPT.with_borrow_mut(|kept| kept.remove(&id)));
    if ON_THE_BROWSERS_THREAD.get() {
      return forget();
    }
    let _ = self.queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
      forget();
      Ok(())
    }));
  }
}

/// For how long the page has stood still for the app to answer it.
pub(super) fn stands_still(page: u64) -> Option<Duration> {
  let since = |kept: &OfPage| kept.holds.filter(|_| kept.page == page);
  KEPT
    .with_borrow(|kept| kept.values().filter_map(since).min())
    .map(|since| since.elapsed())
}

/// Refuses what the pages closed still ask: a page closed with its menu unanswered ends the whole process. Let go of
/// and not refused, WebView2 would do as it does by itself: save the file, open a dialog of its own.
pub(super) fn let_go(closes: impl Fn(u64) -> bool) {
  let left: Vec<_> = KEPT.with_borrow_mut(|kept| kept.extract_if(|_, kept| closes(kept.page)).collect());
  left.into_iter().for_each(|(_, kept)| (kept.refuse)(kept.value));
}

fn refuse<T: 'static>(answered: Box<dyn Any>) {
  if let Ok(answered) = answered.downcast::<Answered<T>>() {
    answered(None);
  }
}

/// WebView2 waits, and often the page's scripts with it, until this is dropped.
pub(super) struct Later(pub(super) ICoreWebView2Deferral);

impl Drop for Later {
  fn drop(&mut self) {
    let _ = unsafe { self.0.Complete() };
  }
}

/// Has the app answer, and answers what it leaves.
pub(super) fn asker(on_request: &OnRequest) -> Rc<dyn Fn(Request)> {
  let on = Arc::clone(on_request);
  Rc::new(move |request| {
    if let Some(left) = on(request) {
      left.by_default();
    }
  })
}

/// A reply that may come from any thread, for `answered`, which stays on this one.
pub(super) fn reply<T: Send + 'static>(page: u64, answered: impl FnOnce(Option<T>) + 'static) -> Result<Reply<T>> {
  reply_of(page, false, answered)
}

/// The same, for what the page stands still until it is given.
pub(super) fn awaited<T: Send + 'static>(page: u64, answered: impl FnOnce(Option<T>) + 'static) -> Result<Reply<T>> {
  reply_of(page, true, answered)
}

fn reply_of<T: Send + 'static>(page: u64, holds: bool, answered: impl FnOnce(Option<T>) + 'static) -> Result<Reply<T>> {
  let queue = DispatcherQueue::GetForCurrentThread()?;
  let answered: Answered<T> = Box::new(answered);
  let kept = Kept::refused_by(page, answered, refuse::<T>, holds)?;
  Ok(Reply::new(move |answer| {
    let answer = Mutex::new(Some((kept, answer)));
    let _ = queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
      let given = answer.lock().unwrap().take();
      if let Some((kept, answer)) = given
        && let Some(answered) = kept.take()
      {
        answered(answer);
      }
      Ok(())
    }));
  }))
}
