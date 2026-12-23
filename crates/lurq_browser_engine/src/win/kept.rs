use std::{
  any::Any,
  cell::{Cell, RefCell},
  collections::HashMap,
  marker::PhantomData,
  sync::Mutex,
};

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral;
use windows::{
  System::{DispatcherQueue, DispatcherQueueHandler},
  core::Result,
};

use crate::{Reply, pending::ON_THE_BROWSERS_THREAD};

type OfPage = (u64, Box<dyn Any>);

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
    let queue = DispatcherQueue::GetForCurrentThread()?;
    let id = NEXT.replace(NEXT.get() + 1);
    KEPT.with_borrow_mut(|kept| kept.insert(id, (page, Box::new(value))));
    Ok(Self {
      id: Some(id),
      queue,
      kind: PhantomData,
    })
  }

  /// `None` on any other thread.
  pub(super) fn take(mut self) -> Option<T> {
    let (_, value) = KEPT.with_borrow_mut(|kept| kept.remove(&self.id.take()?))?;
    value.downcast().ok().map(|value| *value)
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

/// Refuses what the pages closed still ask: a page closed with its menu unanswered ends the whole process.
pub(super) fn let_go(closes: impl Fn(u64) -> bool) {
  let left: Vec<_> = KEPT.with_borrow_mut(|kept| kept.extract_if(|_, (page, _)| closes(*page)).collect());
  drop(left);
}

/// WebView2 waits, and often the page's scripts with it, until this is dropped.
pub(super) struct Later(pub(super) ICoreWebView2Deferral);

impl Drop for Later {
  fn drop(&mut self) {
    let _ = unsafe { self.0.Complete() };
  }
}

/// A reply that may come from any thread, for `answered`, which stays on this one.
pub(super) fn reply<T: Send + 'static>(page: u64, answered: impl FnOnce(Option<T>) + 'static) -> Result<Reply<T>> {
  let queue = DispatcherQueue::GetForCurrentThread()?;
  let answered: Box<dyn FnOnce(Option<T>)> = Box::new(answered);
  let kept = Kept::new(page, answered)?;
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
