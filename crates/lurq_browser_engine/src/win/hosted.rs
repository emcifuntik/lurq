use std::{
  cell::{Cell, RefCell},
  collections::{BTreeMap, VecDeque},
  rc::Rc,
  sync::{Arc, Mutex},
  time::Duration,
};

use serde_json::{Value, json};
use webview2_com::{
  AddScriptToExecuteOnDocumentCreatedCompletedHandler, ContainsFullScreenElementChangedEventHandler,
  CursorChangedEventHandler, DocumentTitleChangedEventHandler, HistoryChangedEventHandler,
  Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, ProcessFailedEventHandler,
  SourceChangedEventHandler, WindowCloseRequestedEventHandler,
};
use windows::{
  Graphics::Capture::GraphicsCaptureItem,
  System::{DispatcherQueue, DispatcherQueueHandler},
  UI::Composition::{ContainerVisual, Visual},
  Win32::{Foundation::RECT, System::Com::CoTaskMemFree},
  core::{HSTRING, Interface, PWSTR, Result},
};
use windows_numerics::Vector2;

use super::{
  AtLast, HOST, Host,
  capture::{self, Bell},
  journal, kept,
  page::State,
  profile::{anchor, close_later, controller},
  requests,
  seat::Seat,
  sessions, wants,
};
use crate::{CdpResult, Error, FrameSink, Journal, PageEvent, PageOptions, Profile, What, input::Input};

pub(super) type OnEvent = Arc<dyn Fn(PageEvent) + Send + Sync>;

pub(super) struct Hosted {
  pub(super) controller: ICoreWebView2Controller,
  pub(super) composition: ICoreWebView2CompositionController,
  pub(super) view: ICoreWebView2,
  root: ContainerVisual,
  pub(super) profile: Profile,
  closing: Cell<bool>,
  pub(super) id: u64,
  sink: Arc<dyn FrameSink>,
  seat: Seat,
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
}

pub(super) struct Making {
  pub(super) id: u64,
  /// `None` for a page that another is to be let go in.
  pub(super) address: Option<String>,
  pub(super) options: PageOptions,
  pub(super) sink: Arc<dyn FrameSink>,
  pub(super) bell: Arc<Bell>,
  pub(super) on_event: OnEvent,
  pub(super) state: Arc<Mutex<State>>,
  pub(super) queue: DispatcherQueue,
  pub(super) journal: Journal,
}

impl Making {
  pub(super) fn make(self) {
    let (on_event, state) = (Arc::clone(&self.on_event), Arc::clone(&self.state));
    let profile = self.options.profile.clone();
    controller(&profile, move |made| {
      let hosted = made.and_then(|composition| self.host(composition).map_err(|error| error.message()));
      if let Err(why) = hosted {
        *state.lock().unwrap() = State::Gone(Some(why.clone()));
        on_event(PageEvent::Failed(why));
      }
    });
  }

  fn host(self, composition: ICoreWebView2CompositionController) -> Result<()> {
    let controller: ICoreWebView2Controller = composition.cast()?;
    let compositor = HOST
      .with_borrow(|host| host.as_ref().map(|host| host.compositor.clone()))
      .ok_or_else(windows::core::Error::empty)?;
    let root = compositor.CreateContainerVisual()?;
    let shown = compositor.CreateContainerVisual()?;
    shown.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
    root.Children()?.InsertAtTop(&shown)?;
    let seat = Seat::new()?;
    let view = unsafe {
      controller.SetParentWindow(seat.window)?;
      let third: ICoreWebView2Controller3 = controller.cast()?;
      third.SetShouldDetectMonitorScaleChanges(false)?;
      third.SetBoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS)?;
      composition.SetRootVisualTarget(&shown)?;
      controller.SetIsVisible(true)?;
      let view = controller.CoreWebView2()?;
      let settings = view.Settings()?;
      settings.SetIsStatusBarEnabled(false)?;
      settings.SetIsScriptEnabled(self.options.runs_scripts)?;
      if let Some(agent) = &self.options.user_agent {
        settings
          .cast::<ICoreWebView2Settings2>()?
          .SetUserAgent(&HSTRING::from(agent))?;
      }
      view.cast::<ICoreWebView2_8>()?.SetIsMuted(self.options.muted)?;
      controller.SetZoomFactor(self.options.zoom)?;
      let [red, green, blue] = self.options.background;
      controller
        .cast::<ICoreWebView2Controller2>()?
        .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
          A: 255,
          R: red,
          G: green,
          B: blue,
        })?;
      view
    };
    let hosted = Rc::new(Hosted {
      controller,
      composition,
      view,
      root,
      profile: self.options.profile.clone(),
      closing: Cell::new(false),
      id: self.id,
      sink: Arc::clone(&self.sink),
      seat,
      scale: Cell::new(1.0),
      dragging: Cell::new(None),
      drags: Cell::new(false),
      untold: RefCell::default(),
      telling: Cell::new(false),
      fingers: RefCell::default(),
      brought: RefCell::default(),
    });
    hosted.takes_drags()?;
    hosted.lay((1280, 720), 1.0)?;
    hosted.tell(&self.on_event, &self.journal)?;
    requests::ask(
      hosted.id,
      &hosted.view,
      &hosted.profile,
      &self.options.on_request,
      &self.on_event,
    )?;
    let wants = wants::ask(hosted.id, &hosted.view, &self.options.on_request)?;
    // The hidden window never has the focus, so the page is told that it does.
    hosted.cdp(
      "Emulation.setFocusEmulationEnabled",
      &json!({ "enabled": true }),
      |_| {},
    );
    let item = GraphicsCaptureItem::CreateFromVisual(&hosted.root.cast::<Visual>()?)?;
    let (id, queue) = (self.id, self.queue.clone());
    let resize = move |size, scale| {
      let _ = queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
        Host::page(id).map_or(Ok(()), |page| page.lay(size, scale))
      }));
    };
    let (sink, bell) = (Arc::clone(&self.sink), Arc::clone(&self.bell));
    let interval = self.options.frame_rate.map_or(Duration::from_millis(1), |rate| {
      Duration::from_secs_f64(1.0 / rate.max(0.1))
    });
    let _ = std::thread::Builder::new()
      .name("browser frames".into())
      .spawn(move || capture::run(item, sink, bell, interval, resize));
    HOST.with_borrow_mut(|host| {
      if let Some(host) = host {
        host.pages.insert(id, Rc::clone(&hosted));
      }
    });
    let (scripts, journal, view) = (
      self.options.start_scripts.clone(),
      self.journal.clone(),
      hosted.view.clone(),
    );
    // A document begun before these are taken would have no start scripts, and its first words would not be kept.
    let ready = Rc::downgrade(&hosted);
    let ready = AtLast::new(move || {
      if let Some(hosted) = ready.upgrade() {
        self.open(&hosted);
      }
    });
    for script in scripts {
      let ready = Rc::clone(&ready);
      let taken = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
        drop(ready);
        Ok(())
      }));
      unsafe { view.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &taken)? };
    }
    let calls = journal::keep(&view, &journal)?.into_iter().chain(wants).collect();
    sessions::speak(&view, calls, &ready)
  }

  fn open(self, hosted: &Hosted) {
    let asked = std::mem::replace(&mut *self.state.lock().unwrap(), State::Open);
    match asked {
      State::Opening(asked) => {
        if let Some(address) = &self.address {
          hosted.go(address);
        }
        asked.into_iter().for_each(|work| work(hosted));
        (self.on_event)(PageEvent::Ready);
      }
      // It was let go of while it was made.
      State::Open | State::Gone(_) => {
        *self.state.lock().unwrap() = State::Gone(None);
        close(self.id);
      }
    }
  }
}

pub(super) fn close(id: u64) {
  let Some(page) = Host::page(id) else { return };
  page.closing.set(true);
  kept::let_go(|of| of == id);
  // Until then it is among the pages, so that it is closed too where the browser ends first.
  anchor(&page.profile.clone(), move || {
    let page = HOST.with_borrow_mut(|host| host.as_mut()?.pages.remove(&id));
    if let Some(page) = page {
      close_later(page.controller.clone(), page);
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
  pub(super) fn is_of(&self, profile: &Profile) -> bool {
    self.profile == *profile && !self.closing.get()
  }

  pub(super) fn lay(&self, (width, height): (u32, u32), scale: f64) -> Result<()> {
    self.scale.set(scale);
    self.root.SetSize(Vector2 {
      X: width as f32,
      Y: height as f32,
    })?;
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

  fn tell(&self, on_event: &OnEvent, journal: &Journal) -> Result<()> {
    let mut token = 0;
    unsafe {
      let (say, journal) = (Arc::clone(on_event), journal.clone());
      self.view.add_SourceChanged(
        &SourceChangedEventHandler::create(Box::new(move |view, _| {
          if let Some(address) = view.and_then(|view| text(|out| view.Source(out))) {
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
      self.view.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |_, _| {
          say(PageEvent::Loading(false));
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
      self.view.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(move |_, _| {
          say(PageEvent::Crashed);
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
    let at = self.seat.at();
    self.seat.go((at.0 ^ 1, at.1));
    let _ = unsafe { self.controller.NotifyParentWindowPositionChanged() };
  }

  /// Before what may open a window of the system's.
  fn settle(&self) {
    if let Some(place) = self.sink.place()
      && self.seat.go(place)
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
