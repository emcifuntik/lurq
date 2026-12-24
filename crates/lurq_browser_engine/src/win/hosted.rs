use std::{
  cell::{Cell, RefCell},
  collections::{BTreeMap, VecDeque},
  rc::Rc,
  sync::Arc,
  time::Duration,
};

use serde_json::{Value, json};
use webview2_com::{
  ContainsFullScreenElementChangedEventHandler, CursorChangedEventHandler, DocumentTitleChangedEventHandler,
  HistoryChangedEventHandler, Microsoft::Web::WebView2::Win32::*, SourceChangedEventHandler,
  WindowCloseRequestedEventHandler,
};
use windows::{
  Win32::{Foundation::RECT, System::Com::CoTaskMemFree},
  core::{HSTRING, Interface, PWSTR, Result},
};
use windows_numerics::Vector2;

use super::{
  HOST, Host,
  alive::Alive,
  capture::Laid,
  kept,
  plan::Plan,
  profile::{anchor, close_later},
  sessions,
  settling::Traffic,
  turns,
};
use crate::{CdpResult, Error, PageEvent, Profile, What, input::Input};

pub(super) type OnEvent = Arc<dyn Fn(PageEvent) + Send + Sync>;

const TAKES_IN: Duration = Duration::from_secs(1);

pub(super) struct Hosted {
  pub(super) plan: Rc<Plan>,
  pub(super) controller: ICoreWebView2Controller,
  pub(super) composition: ICoreWebView2CompositionController,
  pub(super) view: ICoreWebView2,
  closing: Cell<bool>,
  pub(super) id: u64,
  pub(super) scale: Cell<f64>,
  /// What a drag begun in the page carries, and whether the page was told it came in.
  pub(super) dragging: Cell<Option<Value>>,
  pub(super) drags: Cell<bool>,
  /// Of a drag, not yet told to the page; and whether the page is being told.
  pub(super) untold: RefCell<VecDeque<Value>>,
  pub(super) telling: Cell<bool>,
  /// The fingers on the page: each event of the protocol names them all.
  pub(super) fingers: RefCell<BTreeMap<u32, Value>>,
  /// What is dragged over the page from outside.
  pub(super) brought: RefCell<Value>,
  pub(super) alive: Alive,
  pub(super) traffic: Traffic,
}

pub(super) fn close(id: u64) {
  HOST.with_borrow_mut(|host| host.as_mut()?.plans.remove(&id));
  let Some(page) = Host::page(id).filter(|page| !page.closing.replace(true)) else {
    return;
  };
  kept::let_go(|of| of == id);
  // Until it is closed the page is among the others, so that it is closed too where the browser ends first.
  once_told(&page.view.clone(), move || {
    anchor(page.profile(), move || {
      let page = HOST.with_borrow_mut(|host| host.as_mut()?.pages.remove(&id));
      if let Some(page) = page {
        close_later(page.controller.clone(), page);
      }
    });
  });
}

/// Does it once the browser has taken in all that it was told of the page: it answers in order. A page closed while the
/// refusal of its menu is still under way ends the whole process.
pub(super) fn once_told(view: &ICoreWebView2, does: impl FnOnce() + 'static) {
  let does = Rc::new(Cell::new(Some(does)));
  let answered = Rc::clone(&does);
  // Not in the handler, in which nothing may be closed.
  cdp(view, "Page.getNavigationHistory", &json!({}), move |_| {
    if let Some(does) = answered.take() {
      turns::next(does);
    }
  });
  // One that fell answers nothing.
  turns::after(TAKES_IN, move || {
    if let Some(does) = does.take() {
      does();
    }
  });
}

pub(super) unsafe fn text(get: impl FnOnce(*mut PWSTR) -> Result<()>) -> Option<String> {
  let mut given = PWSTR::null();
  get(&mut given).ok()?;
  if given.is_null() {
    return None;
  }
  unsafe {
    let text = given.to_string().ok();
    CoTaskMemFree(Some(given.0.cast()));
    text
  }
}

pub(super) fn cdp(view: &ICoreWebView2, method: &str, params: &Value, answered: impl FnOnce(CdpResult) + 'static) {
  sessions::call(view, "", method, params, answered);
}

pub(super) fn evaluate(view: &ICoreWebView2, script: &str, answered: impl FnOnce(CdpResult) + 'static) {
  let params = json!({ "expression": script, "returnByValue": true, "awaitPromise": true, "userGesture": true });
  cdp(view, "Runtime.evaluate", &params, move |said| {
    answered(said.and_then(|mut said| match said.get("exceptionDetails") {
      Some(thrown) => {
        let what = thrown["exception"]["description"].as_str().or(thrown["text"].as_str());
        Err(Error::Refused(what.unwrap_or("the script threw").to_owned()))
      }
      None => Ok(said["result"]["value"].take()),
    }));
  });
}

impl Hosted {
  pub(super) fn new(
    plan: Rc<Plan>,
    controller: ICoreWebView2Controller,
    composition: ICoreWebView2CompositionController,
    view: ICoreWebView2,
  ) -> Rc<Self> {
    Rc::new(Self {
      id: plan.of.id,
      plan,
      controller,
      composition,
      view,
      closing: Cell::new(false),
      scale: Cell::new(1.0),
      dragging: Cell::new(None),
      drags: Cell::new(false),
      untold: RefCell::default(),
      telling: Cell::new(false),
      fingers: RefCell::default(),
      brought: RefCell::default(),
      alive: Alive::default(),
      traffic: Traffic::default(),
    })
  }

  pub(super) fn profile(&self) -> &Profile {
    &self.plan.of.options.profile
  }

  pub(super) fn is_closing(&self) -> bool {
    self.closing.get()
  }

  pub(super) fn is_of(&self, profile: &Profile) -> bool {
    self.profile() == profile && !self.closing.get()
  }

  pub(super) fn lay(&self, ((width, height), scale): Laid) -> Result<()> {
    self.scale.set(scale);
    *self.plan.of.spoken.size.lock().unwrap() = (width, height);
    if let Some(root) = self.plan.root() {
      root.SetSize(Vector2 {
        X: width as f32,
        Y: height as f32,
      })?;
    }
    unsafe {
      self
        .controller
        .cast::<ICoreWebView2Controller3>()?
        .SetRasterizationScale(scale)?;
      self.controller.SetBounds(RECT {
        left: 0,
        top: 0,
        right: width as i32,
        bottom: height as i32,
      })
    }
  }

  pub(super) fn go(&self, address: &str) {
    let _ = unsafe { self.view.Navigate(&HSTRING::from(address)) };
  }

  pub(super) fn tell(&self) -> Result<()> {
    let on_event = &self.plan.of.on_event;
    let mut token = 0;
    unsafe {
      let (say, journal, plan) = (
        Arc::clone(on_event),
        self.plan.of.journal.clone(),
        Rc::clone(&self.plan),
      );
      self.view.add_SourceChanged(
        &SourceChangedEventHandler::create(Box::new(move |view, _| {
          if let Some(address) = view.and_then(|view| text(|out| view.Source(out))) {
            if !address.is_empty() {
              *plan.at.borrow_mut() = Some(address.clone());
            }
            if journal.options().is_on() {
              journal.write(What::Went(address.clone()));
            }
            say(PageEvent::Address(address));
          }
          Ok(())
        })),
        &mut token,
      )?;
      let say = Arc::clone(on_event);
      self.view.add_DocumentTitleChanged(
        &DocumentTitleChangedEventHandler::create(Box::new(move |view, _| {
          if let Some(title) = view.and_then(|view| text(|out| view.DocumentTitle(out))) {
            say(PageEvent::Title(title));
          }
          Ok(())
        })),
        &mut token,
      )?;
      let say = Arc::clone(on_event);
      self.view.add_HistoryChanged(
        &HistoryChangedEventHandler::create(Box::new(move |view, _| {
          if let Some(view) = view {
            let (mut back, mut forward) = Default::default();
            view.CanGoBack(&mut back)?;
            view.CanGoForward(&mut forward)?;
            say(PageEvent::History {
              back: back.as_bool(),
              forward: forward.as_bool(),
            });
          }
          Ok(())
        })),
        &mut token,
      )?;
      let say = Arc::clone(on_event);
      self.view.add_WindowCloseRequested(
        &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
          say(PageEvent::CloseWanted);
          Ok(())
        })),
        &mut token,
      )?;
      let say = Arc::clone(on_event);
      self.view.add_ContainsFullScreenElementChanged(
        &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |view, _| {
          let mut full = Default::default();
          if let Some(view) = view {
            view.ContainsFullScreenElement(&mut full)?;
            say(PageEvent::FullScreen(full.as_bool()));
          }
          Ok(())
        })),
        &mut token,
      )?;
      let say = Arc::clone(on_event);
      self.composition.add_CursorChanged(
        &CursorChangedEventHandler::create(Box::new(move |composition, _| {
          let mut cursor = 0;
          if let Some(composition) = composition {
            composition.SystemCursorId(&mut cursor)?;
            say(PageEvent::Cursor(cursor));
          }
          Ok(())
        })),
        &mut token,
      )?;
    }
    Ok(())
  }

  pub(super) fn cdp(&self, method: &str, params: &Value, answered: impl FnOnce(CdpResult) + 'static) {
    cdp(&self.view, method, params, answered);
  }

  /// The browser closes its lists where its window is taken elsewhere: a pixel aside, until the next input. Brought
  /// back at once, it would not be seen to have moved.
  pub(super) fn dismiss(&self) {
    let Some(seat) = self.plan.seat() else { return };
    let at = seat.at();
    seat.go((at.0 ^ 1, at.1));
    let _ = unsafe { self.controller.NotifyParentWindowPositionChanged() };
  }

  /// Has the browser know where on the screen the page is: what opens a window of the system's goes by it, and what
  /// reads the screen.
  pub(super) fn settle(&self) {
    if let Some(place) = self.plan.of.sink.place()
      && self.plan.seat().is_some_and(|seat| seat.go(place))
    {
      let _ = unsafe { self.controller.NotifyParentWindowPositionChanged() };
    }
  }

  pub(super) fn input(&self, input: Input) {
    self.settle();
    match input {
      Input::Key(key) => self.cdp("Input.dispatchKeyEvent", &key.cdp(), |_| {}),
      Input::Text(text) => self.cdp("Input.insertText", &json!({ "text": text }), |_| {}),
      Input::Composition(text) => {
        let end = text.encode_utf16().count();
        let params = json!({ "text": text, "selectionStart": end, "selectionEnd": end });
        self.cdp("Input.imeSetComposition", &params, |_| {});
      }
      Input::Mouse {
        x,
        y,
        held,
        modifiers,
        what,
      } => self.mouse((x, y), held, modifiers, what),
      Input::Touch {
        x,
        y,
        id,
        pen,
        pressure,
        what,
      } => self.touch((x, y), id, pen, pressure, what),
      Input::Drag { x, y, what } => self.dragged((x, y), what),
    }
  }
}
