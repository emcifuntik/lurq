use std::{
  cell::Cell,
  pin::Pin,
  sync::{Arc, Condvar, Mutex},
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use crate::Error;

const ANSWER: Duration = Duration::from_secs(30);

thread_local! {
  pub(crate) static ON_THE_BROWSERS_THREAD: Cell<bool> = const { Cell::new(false) };
}

type Then<T> = Box<dyn FnOnce(Result<T, Error>) + Send>;

enum State<T> {
  Waiting(Option<Waker>),
  Then(Then<T>),
  Done(Result<T, Error>),
  Taken,
}

struct Slot<T> {
  state: Mutex<State<T>>,
  done: Condvar,
}

/// An answer that comes later. Dropped, what was asked is still done.
pub struct Pending<T>(Arc<Slot<T>>);

/// Dropped unkept, it answers that the page is gone.
pub(crate) struct Promise<T>(Option<Arc<Slot<T>>>);

pub(crate) fn pending<T>() -> (Promise<T>, Pending<T>) {
  let slot = Arc::new(Slot {
    state: Mutex::new(State::Waiting(None)),
    done: Condvar::new(),
  });
  (Promise(Some(Arc::clone(&slot))), Pending(slot))
}

impl<T> Promise<T> {
  pub(crate) fn keep(mut self, answer: Result<T, Error>) {
    if let Some(slot) = self.0.take() {
      slot.answer(answer);
    }
  }
}

impl<T> Drop for Promise<T> {
  fn drop(&mut self) {
    if let Some(slot) = self.0.take() {
      slot.answer(Err(Error::Gone));
    }
  }
}

impl<T> Slot<T> {
  fn answer(&self, answer: Result<T, Error>) {
    let mut state = self.state.lock().unwrap();
    match std::mem::replace(&mut *state, State::Taken) {
      State::Then(then) => {
        drop(state);
        then(answer);
      }
      State::Waiting(waker) => {
        *state = State::Done(answer);
        drop(state);
        self.done.notify_all();
        if let Some(waker) = waker {
          waker.wake();
        }
      }
      State::Done(_) | State::Taken => {}
    }
  }
}

impl<T> Pending<T> {
  pub(crate) fn now(answer: Result<T, Error>) -> Self {
    let (promise, pending) = pending();
    promise.keep(answer);
    pending
  }

  /// Half a minute at most.
  pub fn wait(self) -> Result<T, Error> {
    self.wait_for(ANSWER)
  }

  pub fn wait_for(self, limit: Duration) -> Result<T, Error> {
    let until = Instant::now() + limit;
    let mut state = self.0.state.lock().unwrap();
    loop {
      if let State::Done(_) = &*state {
        let State::Done(answer) = std::mem::replace(&mut *state, State::Taken) else {
          unreachable!("it was just seen");
        };
        return answer;
      }
      if ON_THE_BROWSERS_THREAD.get() {
        return Err(Error::OwnThread);
      }
      let Some(left) = until.checked_duration_since(Instant::now()) else {
        return Err(Error::Late);
      };
      state = self.0.done.wait_timeout(state, left).unwrap().0;
    }
  }
}

impl<T: Send + 'static> Pending<T> {
  /// Runs on the browser's thread, or at once where the answer is here. It must not block.
  pub fn then(self, then: impl FnOnce(Result<T, Error>) + Send + 'static) {
    let mut state = self.0.state.lock().unwrap();
    match std::mem::replace(&mut *state, State::Taken) {
      State::Done(answer) => {
        drop(state);
        then(answer);
      }
      _ => *state = State::Then(Box::new(then)),
    }
  }

  pub(crate) fn map<U: Send + 'static>(self, map: impl FnOnce(T) -> Result<U, Error> + Send + 'static) -> Pending<U> {
    let (promise, pending) = pending();
    self.then(move |answer| promise.keep(answer.and_then(map)));
    pending
  }
}

impl<T> Future for Pending<T> {
  type Output = Result<T, Error>;

  fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
    let mut state = self.0.state.lock().unwrap();
    match std::mem::replace(&mut *state, State::Taken) {
      State::Done(answer) => Poll::Ready(answer),
      _ => {
        *state = State::Waiting(Some(context.waker().clone()));
        Poll::Pending
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use std::sync::mpsc;

  use super::*;

  #[test]
  fn an_answer_is_waited_for_or_told() {
    let (promise, answer) = pending();
    std::thread::spawn(move || promise.keep(Ok(7)));
    assert_eq!(answer.wait(), Ok(7));

    let (told, heard) = mpsc::channel();
    let (promise, answer) = pending();
    let before = told.clone();
    answer.then(move |answer| before.send(answer).unwrap());
    promise.keep(Ok(1));
    Pending::now(Ok(2)).then(move |answer| told.send(answer).unwrap());
    assert_eq!(heard.iter().collect::<Vec<_>>(), [Ok(1), Ok(2)]);
  }

  #[test]
  fn an_answer_always_comes() {
    let (promise, answer) = pending::<()>();
    drop(promise);
    assert_eq!(answer.wait(), Err(Error::Gone));
    let (_promise, answer) = pending::<()>();
    assert_eq!(answer.wait_for(Duration::from_millis(5)), Err(Error::Late));
  }

  #[test]
  fn waiting_on_the_browsers_thread_is_an_error_at_once() {
    std::thread::spawn(|| {
      ON_THE_BROWSERS_THREAD.set(true);
      let (_promise, answer) = pending::<()>();
      assert_eq!(answer.wait(), Err(Error::OwnThread));
      assert_eq!(Pending::now(Ok(3)).wait(), Ok(3));
    })
    .join()
    .unwrap();
  }
}
