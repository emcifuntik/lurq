use std::{
  collections::HashSet,
  rc::Rc,
  sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
  },
  time::Duration,
};

use serde_json::Value;

use super::{
  Host, Thread,
  capture::Bell,
  data,
  hosted::{Hosted, close, evaluate},
  kept,
  plan::Way,
  settling::settled,
  spoken::Spoken,
  turns,
};
use crate::{
  Area, Error, FrameStats, Items, Journal, Pending, Settle, Settled,
  input::Input,
  pending::{Promise, pending},
};

/// Told of the page, or why there is none.
type Asked = Box<dyn FnOnce(Result<&Rc<Hosted>, Error>) + Send>;

/// A caret past the last letter has no box of its own: the letter's is taken.
const CARET: &str = r"(() => {
  const physical = (...sides) => sides.map(side => side * devicePixelRatio);
  let at = document.activeElement;
  while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement;
  if (!at || at === document.body) return null;
  const said = getSelection();
  if (at.isContentEditable && said.rangeCount) {
    const range = said.getRangeAt(0).cloneRange();
    range.collapse(false);
    let box = range.getClientRects()[0];
    if (box) return physical(box.left, box.top, 1, box.height);
    range.setStart(range.endContainer, Math.max(0, range.endOffset - 1));
    box = [...range.getClientRects()].at(-1);
    if (box) return physical(box.right, box.top, 1, box.height);
  }
  const { left, top, width, height } = at.getBoundingClientRect();
  return physical(left, top, width, height);
})()";

pub(super) enum State {
  /// Made, or made again: with what is to be done then.
  Opening(Vec<Asked>),
  Open,
  /// It crashed or could not be made, and waits to be brought back.
  Down(Error),
  Gone,
}

#[derive(Clone)]
pub struct Page(pub(super) Arc<Opened>);

pub(super) struct Opened {
  pub(super) id: u64,
  pub(super) thread: Arc<Thread>,
  pub(super) bell: Arc<Bell>,
  pub(super) state: Arc<Mutex<State>>,
  pub(super) journal: Journal,
  /// Of `StaysAwake`.
  pub(super) held: Arc<AtomicUsize>,
  pub(super) spoken: Arc<Spoken>,
}

impl Drop for Opened {
  fn drop(&mut self) {
    self.bell.stop();
    let id = self.id;
    *self.state.lock().unwrap() = State::Gone;
    self.thread.run(move || close(id));
  }
}

impl PartialEq for Page {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

impl std::fmt::Debug for Page {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_tuple("Page").field(&self.0.id).finish()
  }
}

impl Page {
  fn tell(&self, work: Asked) {
    let Some(work) = wait(&self.0.state, work) else { return };
    let (id, state) = (self.0.id, Arc::clone(&self.0.state));
    self.0.thread.run(move || match Host::page(id) {
      Some(page) if page.alive.fallen.get().is_none() => work(Ok(&page)),
      // It fell since.
      _ => {
        if let Some(work) = wait(&state, work) {
          work(Err(Error::Gone));
        }
      }
    });
  }

  /// A page that is not there has nothing done to it.
  pub(super) fn with(&self, work: impl FnOnce(&Rc<Hosted>) + Send + 'static) {
    self.tell(Box::new(move |page| {
      if let Ok(page) = page {
        page.used();
        work(page);
      }
    }));
  }

  fn act(&self, way: Way) {
    let id = self.0.id;
    let lies = {
      let mut state = self.0.state.lock().unwrap();
      let lies = matches!(*state, State::Down(_));
      if lies {
        *state = State::Opening(Vec::new());
      }
      lies
    };
    if lies {
      self.0.thread.run(move || {
        if let Some(plan) = Host::plan(id) {
          plan.revive(way);
        }
      });
    } else {
      self.with(move |page| {
        page.act(way);
      });
    }
  }

  pub fn go(&self, address: &str) {
    self.act(Way::To(address.to_owned()));
  }

  pub fn back(&self) {
    self.act(Way::Back);
  }

  pub fn forward(&self) {
    self.act(Way::Forward);
  }

  /// Brings a page that crashed back.
  pub fn reload(&self) {
    self.act(Way::Again);
  }

  /// Stops what loads, and a script that never ends.
  pub fn stop(&self) {
    self.with(|page| {
      let _ = unsafe { page.view.Stop() };
      page.free();
    });
  }

  /// What the processes that show the page take, in bytes. Pages of one site may be in one process, which is then of
  /// each.
  pub fn memory(&self) -> Pending<u64> {
    let (promise, answer) = pending();
    self.tell(Box::new(move |page| match page {
      Ok(page) => page.memory(promise),
      Err(error) => promise.keep(Err(error)),
    }));
    answer
  }

  pub fn input(&self, input: Input) {
    self.with(move |page| page.input(input));
  }

  /// Closes what the system draws over the page, a `<select>`'s list among them: what shows the page lost the focus.
  pub fn dismiss(&self) {
    self.tell(Box::new(|page| drop(page.map(|page| page.dismiss()))));
  }

  /// Where text is typed, in physical pixels of the page: x, y, width and height. The caret where the page says it,
  /// else the field.
  pub fn caret(&self) -> Pending<Option<[f64; 4]>> {
    self.eval(CARET).map(|said| {
      let at: Option<Vec<_>> = said.as_array().map(|at| at.iter().filter_map(Value::as_f64).collect());
      Ok(at.and_then(|at| at.try_into().ok()))
    })
  }

  /// Where the page is shown, or whether it is, is no longer as it was.
  pub fn look(&self) {
    self.0.bell.look();
  }

  pub fn frame_stats(&self) -> FrameStats {
    *self.0.bell.stats.lock().unwrap()
  }

  /// Has `work` answer on the browser's thread.
  fn ask<T: Send + 'static>(&self, work: impl FnOnce(&Hosted, Promise<T>) + Send + 'static) -> Pending<T> {
    let (promise, answer) = pending();
    self.tell(Box::new(move |page| match page {
      Ok(page) => {
        page.used();
        work(page, promise);
      }
      Err(error) => promise.keep(Err(error)),
    }));
    answer
  }

  /// Any method of the DevTools protocol.
  pub fn cdp(&self, method: &str, params: Value) -> Pending<Value> {
    let method = method.to_owned();
    self.ask(move |page, answer| page.cdp(&method, &params, move |said| answer.keep(said)))
  }

  /// The value of the last expression, a promise's once it is kept. What the script throws is an error.
  pub fn eval(&self, script: &str) -> Pending<Value> {
    let script = script.to_owned();
    self.ask(move |page, answer| evaluate(&page.view, &script, move |said| answer.keep(said)))
  }

  /// What the site the page is at keeps, read apart from the page's scripts.
  pub fn storage(&self, area: Area) -> Pending<Items> {
    self.ask(move |page, answer| data::page_storage(&page.view, area, answer))
  }

  /// An item with no value is removed.
  pub fn change_storage(&self, area: Area, changes: impl IntoIterator<Item = (String, Option<String>)>) -> Pending<()> {
    let changes = changes.into_iter().collect();
    self.ask(move |page, answer| data::change_page_storage(&page.view, area, changes, answer))
  }

  /// Watches what comes of what is done from here on: `page.watch()`, then the act, then `settled`.
  pub fn watch(&self) -> Watch {
    let (promise, before) = pending();
    self.tell(Box::new(move |page| promise.keep(page.map(|page| page.watch()))));
    Watch {
      page: self.clone(),
      before,
    }
  }

  /// Neither hides nor sleeps until this is dropped, though nobody sees it.
  pub fn stay_awake(&self) -> StaysAwake {
    self.0.held.fetch_add(1, Ordering::Relaxed);
    self.with(Hosted::look);
    StaysAwake(self.clone())
  }

  /// Whether its scripts stand still until the app answers: a dialog of theirs, a window they open, a sign-in.
  pub fn stands_still(&self) -> Pending<bool> {
    let (promise, answer) = pending();
    self.tell(Box::new(move |page| {
      promise.keep(page.map(|page| kept::stands_still(page.id).is_some()));
    }));
    answer
  }

  /// A while, told by the browser's thread: a clock for work that has no runtime.
  pub fn after(&self, delay: Duration) -> Pending<()> {
    let (promise, over) = pending();
    self
      .0
      .thread
      .run(move || turns::after(delay, move || promise.keep(Ok(()))));
    over
  }

  pub fn journal(&self) -> &Journal {
    &self.0.journal
  }

  /// A domain sends events once it is enabled (`Network.enable`), and again after `PageEvent::Ready`.
  pub fn on_cdp(&self, event: &str, told: impl Fn(Value) + Send + 'static) {
    let (id, event) = (self.0.id, event.to_owned());
    self.0.thread.run(move || {
      if let Some(plan) = Host::plan(id) {
        plan.hears(event, told);
      }
    });
  }
}

#[must_use]
pub struct StaysAwake(Page);

impl Drop for StaysAwake {
  fn drop(&mut self) {
    let page = &self.0.0;
    page.held.fetch_sub(1, Ordering::Relaxed);
    let id = page.id;
    page.thread.run(move || {
      if let Some(page) = Host::page(id) {
        page.look();
      }
    });
  }
}

/// What goes on in a page since an act.
pub struct Watch {
  page: Page,
  before: Pending<HashSet<(String, String)>>,
}

impl Watch {
  /// Once the page settled, or the limit came.
  pub fn settled(self, settle: Settle) -> Pending<Settled> {
    let (promise, answer) = pending();
    let page = self.page;
    self.before.then(move |before| match before {
      Ok(before) => page.tell(Box::new(move |page| match page {
        Ok(page) => settled(page.id, before, settle, promise),
        Err(error) => promise.keep(Err(error)),
      })),
      Err(error) => promise.keep(Err(error)),
    });
    answer
  }
}

/// Gives the work back where it need not wait. What cannot be done is told so.
fn wait(state: &Mutex<State>, work: Asked) -> Option<Asked> {
  let mut state = state.lock().unwrap();
  let why = match &mut *state {
    State::Open => return Some(work),
    State::Opening(asked) => {
      asked.push(work);
      return None;
    }
    State::Down(why) => why.clone(),
    State::Gone => Error::Gone,
  };
  drop(state);
  work(Err(why));
  None
}
