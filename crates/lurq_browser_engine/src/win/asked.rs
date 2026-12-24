//! What WebView2 was asked and has not answered. Of a process that ended it says nothing, so the answer is given here.

use std::{
  cell::{Cell, RefCell},
  collections::HashMap,
  rc::{Rc, Weak},
};

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use windows::core::Interface;

use crate::Error;

type Answer<T> = Box<dyn FnOnce(Result<T, Error>)>;

trait Owed {
  fn refuse(&self, why: Error);
}

/// By their numbers, each with the view that was asked.
type AllOwed = HashMap<u64, (usize, Weak<dyn Owed>)>;

thread_local! {
  static OWED: RefCell<AllOwed> = RefCell::default();
  static NEXT: Cell<u64> = const { Cell::new(0) };
}

pub(super) struct Asked<T> {
  number: u64,
  answer: Cell<Option<Answer<T>>>,
}

pub(super) fn of(view: &ICoreWebView2) -> usize {
  view.as_raw() as usize
}

impl<T: 'static> Asked<T> {
  pub(super) fn new(view: &ICoreWebView2, answer: impl FnOnce(Result<T, Error>) + 'static) -> Rc<Self> {
    let asked = Rc::new(Self {
      number: NEXT.replace(NEXT.get() + 1),
      answer: Cell::new(Some(Box::new(answer))),
    });
    let owed: Rc<dyn Owed> = Rc::clone(&asked) as _;
    OWED.with_borrow_mut(|all| all.insert(asked.number, (of(view), Rc::downgrade(&owed))));
    asked
  }

  /// The first answer is the one.
  pub(super) fn answer(&self, said: Result<T, Error>) {
    if let Some(answer) = self.answer.take() {
      forget(self.number);
      answer(said);
    }
  }
}

impl<T: 'static> Owed for Asked<T> {
  fn refuse(&self, why: Error) {
    self.answer(Err(why));
  }
}

impl<T> Drop for Asked<T> {
  fn drop(&mut self) {
    forget(self.number);
  }
}

fn forget(number: u64) {
  let _ = OWED.try_with(|all| all.borrow_mut().remove(&number));
}

pub(super) fn owes(view: &ICoreWebView2) -> bool {
  OWED.with_borrow(|all| all.values().any(|(whose, _)| *whose == of(view)))
}

/// `whose` is the view it is `of`.
pub(super) fn crashed(whose: usize) {
  let owed: Vec<_> = OWED.with_borrow(|all| {
    let owed = all.values().filter(|(view, _)| *view == whose);
    owed.filter_map(|(_, owed)| owed.upgrade()).collect()
  });
  owed.iter().for_each(|owed| owed.refuse(Error::Crashed));
}
