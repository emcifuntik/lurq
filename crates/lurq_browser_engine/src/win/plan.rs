//! What a page is made of, and made again of where its browser fell.

use std::{
  cell::{Cell, OnceCell, RefCell},
  rc::Rc,
  sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
  },
  time::{Duration, Instant},
};

use serde_json::Value;
use webview2_com::{AddScriptToExecuteOnDocumentCreatedCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::{
  Graphics::Capture::GraphicsCaptureItem,
  System::{DispatcherQueue, DispatcherQueueHandler},
  UI::Composition::{ContainerVisual, Visual},
  core::{HSTRING, Interface, Result},
};
use windows_numerics::Vector2;

use super::{
  AtLast, HOST, Host,
  capture::{self, Bell, Laid},
  fields,
  hosted::{Hosted, OnEvent, close},
  journal,
  page::State,
  profile::{close_later, controller},
  requests,
  seat::Seat,
  sessions,
  spoken::Spoken,
  wants,
};
use crate::{Crash, Error, FrameSink, Journal, Life, PageEvent, PageOptions, Unseen};

/// As it comes from the thread that opened the page.
pub(super) struct Making {
  pub(super) id: u64,
  pub(super) options: PageOptions,
  pub(super) sink: Arc<dyn FrameSink>,
  pub(super) bell: Arc<Bell>,
  pub(super) on_event: OnEvent,
  pub(super) state: Arc<Mutex<State>>,
  pub(super) journal: Journal,
  pub(super) held: Arc<AtomicUsize>,
  pub(super) spoken: Arc<Spoken>,
}

/// Stays while the pages in it come and go.
pub(super) struct Stage {
  pub(super) root: ContainerVisual,
  pub(super) seat: Seat,
}

pub(super) enum Way {
  To(String),
  Back,
  Forward,
  Again,
}

type Heard = (String, Rc<dyn Fn(Value)>);

pub(super) struct Plan {
  pub(super) of: Making,
  stage: OnceCell<Stage>,
  /// Where the page is; and where it goes, until it is there. `None` for one another page is to be let go in.
  pub(super) at: RefCell<Option<String>>,
  pub(super) going: RefCell<Option<String>>,
  /// As it was last seen, and whether it is seen now: `None` for one never shown.
  pub(super) laid: Cell<Option<Laid>>,
  pub(super) seen: Cell<Option<bool>>,
  falls: RefCell<Vec<Instant>>,
  heard: RefCell<Vec<Heard>>,
}

impl Plan {
  pub(super) fn new(of: Making, address: Option<String>) -> Rc<Self> {
    Rc::new(Self {
      of,
      stage: OnceCell::new(),
      at: RefCell::new(address),
      going: RefCell::default(),
      laid: Cell::new(None),
      seen: Cell::new(None),
      falls: RefCell::default(),
      heard: RefCell::default(),
    })
  }

  pub(super) fn say(&self, event: PageEvent) {
    (self.of.on_event)(event);
  }

  pub(super) fn is_held_awake(&self) -> bool {
    self.of.held.load(Ordering::Relaxed) > 0
  }

  pub(super) fn is_to_hide(&self) -> bool {
    self.seen.get() == Some(false) && self.of.options.unseen != Unseen::Awake && !self.is_held_awake()
  }

  pub(super) fn hears(&self, event: String, told: impl Fn(Value) + 'static) {
    let heard: Heard = (event, Rc::new(told));
    if let Some(page) = Host::page(self.of.id) {
      hear(&page.view, &heard);
    }
    self.heard.borrow_mut().push(heard);
  }

  pub(super) fn make(self: Rc<Self>) {
    let profile = self.of.options.profile.clone();
    controller(&profile, move |made| {
      let hosted = made.and_then(|composition| self.host(composition).map_err(|error| error.message()));
      if let Err(why) = hosted {
        let half = HOST.with_borrow_mut(|host| host.as_mut()?.pages.remove(&self.of.id));
        if let Some(half) = half {
          close_later(half.controller.clone(), half);
        }
        self.lie(Life::Failed(why));
      }
    });
  }

  fn stage(&self) -> Result<&Stage> {
    if let Some(stage) = self.stage.get() {
      return Ok(stage);
    }
    let compositor = HOST
      .with_borrow(|host| host.as_ref().map(|host| host.compositor.clone()))
      .ok_or_else(windows::core::Error::empty)?;
    let root = compositor.CreateContainerVisual()?;
    root.SetSize(Vector2 { X: 1280.0, Y: 720.0 })?;
    let item = GraphicsCaptureItem::CreateFromVisual(&root.cast::<Visual>()?)?;
    let stage = Stage {
      root,
      seat: Seat::new(&self.of.spoken)?,
    };
    let (id, queue) = (self.of.id, DispatcherQueue::GetForCurrentThread()?);
    let seen = move |laid| {
      let _ = queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
        Host::seen(id, laid);
        Ok(())
      }));
    };
    let (sink, bell) = (Arc::clone(&self.of.sink), Arc::clone(&self.of.bell));
    let interval = self.of.options.frame_rate.map_or(Duration::from_millis(1), |rate| {
      Duration::from_secs_f64(1.0 / rate.max(0.1))
    });
    let _ = std::thread::Builder::new()
      .name("browser frames".into())
      .spawn(move || capture::run(item, sink, bell, interval, seen));
    Ok(self.stage.get_or_init(|| stage))
  }

  fn dress(&self, controller: &ICoreWebView2Controller) -> Result<ICoreWebView2> {
    let options = &self.of.options;
    unsafe {
      let third: ICoreWebView2Controller3 = controller.cast()?;
      third.SetShouldDetectMonitorScaleChanges(false)?;
      third.SetBoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS)?;
      controller.SetIsVisible(true)?;
      let view = controller.CoreWebView2()?;
      let settings = view.Settings()?;
      settings.SetIsStatusBarEnabled(false)?;
      settings.SetIsScriptEnabled(options.runs_scripts)?;
      settings
        .cast::<ICoreWebView2Settings4>()?
        .SetIsGeneralAutofillEnabled(options.autofill)?;
      if let Some(agent) = &options.user_agent {
        settings
          .cast::<ICoreWebView2Settings2>()?
          .SetUserAgent(&HSTRING::from(agent))?;
      }
      view.cast::<ICoreWebView2_8>()?.SetIsMuted(options.muted)?;
      controller.SetZoomFactor(options.zoom)?;
      let [red, green, blue] = options.background;
      controller
        .cast::<ICoreWebView2Controller2>()?
        .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
          A: 255,
          R: red,
          G: green,
          B: blue,
        })?;
      Ok(view)
    }
  }

  fn host(self: &Rc<Self>, composition: ICoreWebView2CompositionController) -> Result<()> {
    let stage = self.stage()?;
    let controller: ICoreWebView2Controller = composition.cast()?;
    let shown = stage.root.Compositor()?.CreateContainerVisual()?;
    shown.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
    // One that fell may have left what it drew.
    stage.root.Children()?.RemoveAll()?;
    stage.root.Children()?.InsertAtTop(&shown)?;
    unsafe {
      controller.SetParentWindow(stage.seat.window)?;
      composition.SetRootVisualTarget(&shown)?;
    }
    let view = self.dress(&controller)?;
    let hosted = Hosted::new(Rc::clone(self), controller, composition, view);
    hosted.takes_drags()?;
    hosted.lay(self.laid.get().unwrap_or(((1280, 720), 1.0)))?;
    hosted.tell()?;
    hosted.hear_life()?;
    let options = &self.of.options;
    let (id, view) = (self.of.id, &hosted.view);
    requests::ask(id, view, &options.profile, &options.on_request, &self.of.on_event)?;
    let wants = wants::ask(id, view, &options.on_request)?;
    // The hidden window never has the focus, so the page is told that it does.
    hosted.has_focus(true);
    self.heard.borrow().iter().for_each(|heard| hear(view, heard));
    HOST.with_borrow_mut(|host| {
      if let Some(host) = host {
        host.pages.insert(id, Rc::clone(&hosted));
      }
    });
    // A document begun before these are taken would have no start scripts, and its first words would not be kept.
    let ready = Rc::downgrade(&hosted);
    let plan = Rc::clone(self);
    let ready = AtLast::new(move || {
      if let Some(hosted) = ready.upgrade().filter(|page| page.alive.fallen.get().is_none()) {
        plan.open(&hosted);
      }
    });
    for script in &options.start_scripts {
      let ready = Rc::clone(&ready);
      let taken = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
        drop(ready);
        Ok(())
      }));
      unsafe { view.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &taken)? };
    }
    let fields = match options.system_pickers {
      true => Vec::new(),
      false => fields::hand_over(id, view, &options.on_request)?,
    };
    let calls = journal::keep(view, &self.of.journal)?
      .into_iter()
      .chain(wants)
      .chain(fields)
      .collect();
    sessions::speak(view, calls, &ready)
  }

  fn open(&self, hosted: &Rc<Hosted>) {
    let address = self.at.borrow().clone();
    if let Some(address) = address {
      hosted.go(&address);
    }
    if self.is_open(hosted) {
      self.say(PageEvent::Ready);
      hosted.look();
    }
  }

  /// The page is there: what waited for it is done. False where it was let go of meanwhile.
  pub(super) fn is_open(&self, hosted: &Rc<Hosted>) -> bool {
    let was = {
      let mut state = self.of.state.lock().unwrap();
      match &*state {
        State::Gone => State::Gone,
        _ => std::mem::replace(&mut *state, State::Open),
      }
    };
    match was {
      State::Gone => {
        close(self.of.id);
        return false;
      }
      State::Opening(asked) => asked.into_iter().for_each(|work| work(Ok(hosted))),
      _ => {}
    }
    self.say(PageEvent::Life(Life::Awake));
    true
  }

  /// Whether a page that fell once more is loaded again by itself.
  pub(super) fn is_revived(&self) -> bool {
    let revive = self.of.options.revive;
    let mut falls = self.falls.borrow_mut();
    falls.retain(|at| at.elapsed() < revive.within);
    let revived = falls.len() < revive.times;
    if revived {
      falls.push(Instant::now());
    }
    revived
  }

  /// What is asked of the page waits until it is there again.
  pub(super) fn wait(&self) {
    let mut state = self.of.state.lock().unwrap();
    if matches!(*state, State::Open | State::Down(_)) {
      *state = State::Opening(Vec::new());
    }
  }

  /// The page is not there until the app has it loaded again.
  pub(super) fn lie(&self, life: Life) {
    let why = match &life {
      Life::Failed(why) => Error::NoBrowser(why.clone()),
      _ => Error::Crashed,
    };
    let waited = {
      let mut state = self.of.state.lock().unwrap();
      match &mut *state {
        State::Gone => return,
        now => std::mem::replace(now, State::Down(why.clone())),
      }
    };
    if let State::Opening(asked) = waited {
      asked.into_iter().for_each(|work| work(Err(why.clone())));
    }
    self.say(PageEvent::Loading(false));
    self.say(PageEvent::Life(life));
  }

  /// Brings the page back: in its own view, where that lives, and else in a new one.
  pub(super) fn revive(self: Rc<Self>, way: Way) {
    self.wait();
    match Host::page(self.of.id) {
      Some(page) => page.come(way),
      None => {
        if let Way::To(address) = way {
          *self.at.borrow_mut() = Some(address);
        }
        Host::begin_again();
        super::when_started(Box::new(move || self.make()));
      }
    }
  }

  pub(super) fn crashed(&self, crash: Crash) {
    if self.of.journal.options().is_on() {
      self.of.journal.write(crate::What::Crashed(crash));
    }
  }

  pub(super) fn seat(&self) -> Option<&Seat> {
    self.stage.get().map(|stage| &stage.seat)
  }

  pub(super) fn root(&self) -> Option<&ContainerVisual> {
    self.stage.get().map(|stage| &stage.root)
  }
}

fn hear(view: &ICoreWebView2, (event, told): &Heard) {
  let told = Rc::clone(told);
  let _ = sessions::hear(view, event, move |_, _, said| told(said));
}
