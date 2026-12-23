use std::sync::{Arc, Mutex};

use serde_json::Value;
use webview2_com::DevToolsProtocolEventReceivedEventHandler;
use windows::core::HSTRING;

use super::{
  Host, Thread,
  capture::Bell,
  data,
  hosted::{Hosted, close, evaluate, text},
};
use crate::{
  Area, Error, FrameStats, Items, Journal, Pending,
  input::Input,
  pending::{Promise, pending},
};

type Asked = Box<dyn FnOnce(&Hosted) + Send>;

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
  Opening(Vec<Asked>),
  Open,
  /// With why it was never made, where it was not.
  Gone(Option<String>),
}

#[derive(Clone)]
pub struct Page(pub(super) Arc<Opened>);

pub(super) struct Opened {
  pub(super) id: u64,
  pub(super) thread: Arc<Thread>,
  pub(super) bell: Arc<Bell>,
  pub(super) state: Arc<Mutex<State>>,
  pub(super) journal: Journal,
}

impl Drop for Opened {
  fn drop(&mut self) {
    self.bell.stop();
    let id = self.id;
    let state = std::mem::replace(&mut *self.state.lock().unwrap(), State::Gone(None));
    if matches!(state, State::Open) {
      self.thread.run(move || close(id));
    }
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
  pub(super) fn with(&self, work: impl FnOnce(&Hosted) + Send + 'static) -> bool {
    let mut state = self.0.state.lock().unwrap();
    match &mut *state {
      State::Opening(asked) => {
        asked.push(Box::new(work));
        true
      }
      State::Open => {
        let id = self.0.id;
        self.0.thread.run(move || {
          if let Some(page) = Host::page(id) {
            work(&page);
          }
        })
      }
      State::Gone(_) => false,
    }
  }

  fn gone(&self) -> Error {
    match &*self.0.state.lock().unwrap() {
      State::Gone(Some(why)) => Error::NoBrowser(why.clone()),
      _ => Error::Gone,
    }
  }

  pub fn go(&self, address: &str) {
    let address = address.to_owned();
    self.with(move |page| page.go(&address));
  }

  pub fn back(&self) {
    self.with(|page| drop(unsafe { page.view.GoBack() }));
  }

  pub fn forward(&self) {
    self.with(|page| drop(unsafe { page.view.GoForward() }));
  }

  pub fn reload(&self) {
    self.with(|page| drop(unsafe { page.view.Reload() }));
  }

  pub fn input(&self, input: Input) {
    self.with(move |page| page.input(input));
  }

  /// Closes what the system draws over the page, a `<select>`'s list among them: what shows the page lost the focus.
  pub fn dismiss(&self) {
    self.with(|page| page.dismiss());
  }

  /// Where text is typed, in physical pixels of the page: x, y, width and height. The caret where the page says it,
  /// else the field.
  pub fn caret(&self) -> Pending<Option<[f64; 4]>> {
    self.eval(CARET).map(|said| {
      let at: Option<Vec<_>> = said.as_array().map(|at| at.iter().filter_map(Value::as_f64).collect());
      Ok(at.and_then(|at| at.try_into().ok()))
    })
  }

  pub fn look(&self) {
    self.0.bell.look();
  }

  pub fn frame_stats(&self) -> FrameStats {
    *self.0.bell.stats.lock().unwrap()
  }

  /// Has `work` answer on the browser's thread.
  fn ask<T: Send + 'static>(&self, work: impl FnOnce(&Hosted, Promise<T>) + Send + 'static) -> Pending<T> {
    let (promise, answer) = pending();
    match self.with(move |page| work(page, promise)) {
      true => answer,
      false => Pending::now(Err(self.gone())),
    }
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

  pub fn journal(&self) -> &Journal {
    &self.0.journal
  }

  /// A domain sends events once it is enabled (`Network.enable`).
  pub fn on_cdp(&self, event: &str, told: impl Fn(Value) + Send + 'static) {
    let event = event.to_owned();
    self.with(move |page| {
      let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, event| {
        let said = event.and_then(|event| unsafe { text(|out| event.ParameterObjectAsJson(out)) });
        if let Some(said) = said.and_then(|said| serde_json::from_str(&said).ok()) {
          told(said);
        }
        Ok(())
      }));
      let mut token = 0;
      unsafe {
        if let Ok(events) = page.view.GetDevToolsProtocolEventReceiver(&HSTRING::from(event)) {
          let _ = events.add_DevToolsProtocolEventReceived(&handler, &mut token);
        }
      }
    });
  }
}
