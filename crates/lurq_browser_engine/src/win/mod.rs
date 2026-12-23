//! WebView2 on its own thread. Every COM object here is used on that thread only, which is what the `unsafe` blocks
//! rely on.

mod capture;
pub(crate) mod data;
mod hand;
mod hosted;
mod journal;
mod kept;
mod page;
mod profile;
mod requests;
mod seat;
mod sessions;
mod wants;

use std::{
  cell::RefCell,
  collections::HashMap,
  rc::Rc,
  sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
    mpsc,
  },
  thread::JoinHandle,
};

use capture::Bell;
pub use capture::Lease;
use hosted::{Hosted, Making, OnEvent};
pub use page::Page;
use page::{Opened, State};
use webview2_com::{
  CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*,
};
use windows::{
  System::{DispatcherQueue, DispatcherQueueController, DispatcherQueueHandler},
  UI::Composition::Compositor,
  Win32::{
    Foundation::HWND,
    System::{
      Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
      WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions},
    },
    UI::{
      HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
      WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, TranslateMessage, WINDOW_EX_STYLE,
        WINDOW_STYLE,
      },
    },
  },
  core::{HSTRING, Interface, Result, w},
};

use crate::{
  EngineOptions, Error, FrameSink, Journal, PageEvent, PageOptions, Profile, ProfileData,
  pending::ON_THE_BROWSERS_THREAD,
};

/// Else a press or a key before a page's first frame is dropped with no word, and an agent is that quick.
const EARLY_INPUT: &str = "--allow-pre-commit-input";

type Work = Box<dyn FnOnce() + Send>;

/// Runs what it holds when the last who shares it lets go.
pub(crate) struct AtLast(Option<Box<dyn FnOnce()>>);

impl AtLast {
  fn new(then: impl FnOnce() + 'static) -> Rc<Self> {
    Rc::new(Self(Some(Box::new(then))))
  }
}

impl Drop for AtLast {
  fn drop(&mut self) {
    if let Some(then) = self.0.take() {
      then();
    }
  }
}

thread_local! {
  static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

struct Host {
  compositor: Compositor,
  window: HWND,
  environment: Option<ICoreWebView2Environment3>,
  failed: Option<String>,
  waiting: Vec<Work>,
  pages: HashMap<u64, Rc<Hosted>>,
  anchors: HashMap<Profile, ICoreWebView2Controller>,
}

impl Host {
  fn page(id: u64) -> Option<Rc<Hosted>> {
    HOST.with_borrow(|host| host.as_ref()?.pages.get(&id).cloned())
  }
}

#[derive(Clone)]
pub struct Engine(Arc<Thread>);

struct Thread {
  queue: DispatcherQueue,
  joined: Mutex<Option<JoinHandle<()>>>,
  pages: AtomicU64,
}

impl Thread {
  fn run(&self, work: impl FnOnce() + Send + 'static) -> bool {
    let work = Mutex::new(Some(work));
    self
      .queue
      .TryEnqueue(&DispatcherQueueHandler::new(move || {
        let work = work.lock().unwrap().take();
        if let Some(work) = work {
          work();
        }
        Ok(())
      }))
      .unwrap_or(false)
  }
}

impl Drop for Thread {
  fn drop(&mut self) {
    // The browser takes the refusals in before its pages are closed.
    self.run(|| kept::let_go(|_| true));
    self.run(|| {
      let host = HOST.with_borrow_mut(Option::take);
      if let Some(host) = host {
        let pages = host.pages.values().map(|page| &page.controller);
        for controller in pages.chain(host.anchors.values()) {
          let _ = unsafe { controller.Close() };
        }
      }
      profile::end();
    });
    // The last clone may be dropped by an event handler, on this very thread.
    if let Some(thread) = self.joined.get_mut().unwrap().take()
      && thread.thread().id() != std::thread::current().id()
    {
      let _ = thread.join();
    }
  }
}

impl Engine {
  pub fn start(options: EngineOptions) -> std::result::Result<Self, Error> {
    let (ready, started) = mpsc::channel();
    let thread = std::thread::Builder::new()
      .name("browser".into())
      .spawn(move || run(options, &ready))
      .map_err(|error| Error::NoBrowser(error.to_string()))?;
    let queue = started
      .recv()
      .map_err(|_| Error::NoBrowser("its thread ended".into()))?
      .map_err(|error: windows::core::Error| Error::NoBrowser(error.message()))?;
    Ok(Self(Arc::new(Thread {
      queue,
      joined: Mutex::new(Some(thread)),
      pages: AtomicU64::new(0),
    })))
  }

  /// `on_event` runs on the browser's thread and must not block.
  pub fn open(
    &self,
    address: &str,
    options: PageOptions,
    sink: Arc<dyn FrameSink>,
    on_event: impl Fn(PageEvent) + Send + Sync + 'static,
  ) -> Page {
    self.make(Some(address.to_owned()), options, sink, Arc::new(on_event))
  }

  /// A page that goes nowhere yet, for one that asks for a window: `Opens::In`.
  pub fn blank(
    &self,
    options: PageOptions,
    sink: Arc<dyn FrameSink>,
    on_event: impl Fn(PageEvent) + Send + Sync + 'static,
  ) -> Page {
    self.make(None, options, sink, Arc::new(on_event))
  }

  fn make(&self, address: Option<String>, options: PageOptions, sink: Arc<dyn FrameSink>, on_event: OnEvent) -> Page {
    let id = self.0.pages.fetch_add(1, Ordering::Relaxed);
    let bell = Arc::new(Bell::default());
    let page = Page(Arc::new(Opened {
      id,
      thread: Arc::clone(&self.0),
      bell: Arc::clone(&bell),
      state: Arc::new(Mutex::new(State::Opening(Vec::new()))),
      journal: Journal::new(options.journal.clone()),
    }));
    let making = Making {
      id,
      address,
      options,
      sink,
      bell,
      on_event,
      journal: page.0.journal.clone(),
      state: Arc::clone(&page.0.state),
      queue: self.0.queue.clone(),
    };
    self.0.run(move || when_started(Box::new(move || making.make())));
    page
  }

  /// What a profile has, with no page of it open.
  pub fn data(&self, profile: &Profile) -> ProfileData {
    ProfileData {
      engine: self.clone(),
      profile: profile.clone(),
    }
  }

  /// Does the work on the browser's thread, once the browser is started or is known not to start.
  pub(crate) fn started(&self, work: impl FnOnce() + Send + 'static) {
    self.0.run(move || when_started(Box::new(work)));
  }
}

fn run(options: EngineOptions, ready: &mpsc::Sender<Result<DispatcherQueue>>) {
  ON_THE_BROWSERS_THREAD.set(true);
  // Held for as long as the loop runs: a page still being made as the browser ends is closed, and the loop ended, by
  // it.
  let _queue = match start(options).and_then(|controller| Ok((controller.DispatcherQueue()?, controller))) {
    Ok((queue, controller)) => {
      let _ = ready.send(Ok(queue));
      controller
    }
    Err(error) => {
      let _ = ready.send(Err(error));
      return;
    }
  };
  let mut message = MSG::default();
  unsafe {
    while GetMessageW(&mut message, None, 0, 0).as_bool() {
      let _ = TranslateMessage(&message);
      DispatchMessageW(&message);
    }
  }
}

fn start(options: EngineOptions) -> Result<DispatcherQueueController> {
  unsafe {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    // Otherwise WebView2 multiplies the page's scale by the monitor's.
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let controller = CreateDispatcherQueueController(DispatcherQueueOptions {
      dwSize: size_of::<DispatcherQueueOptions>() as u32,
      threadType: DQTYPE_THREAD_CURRENT,
      apartmentType: DQTAT_COM_NONE,
    })?;
    let window = CreateWindowExW(
      WINDOW_EX_STYLE::default(),
      w!("STATIC"),
      w!("browser"),
      WINDOW_STYLE::default(),
      0,
      0,
      0,
      0,
      Some(HWND_MESSAGE),
      None,
      None,
      None,
    )?;
    HOST.set(Some(Host {
      compositor: Compositor::new()?,
      window,
      environment: None,
      failed: None,
      waiting: Vec::new(),
      pages: HashMap::new(),
      anchors: HashMap::new(),
    }));
    let set = CoreWebView2EnvironmentOptions::default();
    set.set_additional_browser_arguments(format!("{EARLY_INPUT} {}", options.switches));
    set.set_language(options.language);
    let made = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|result, environment| {
      started(result.and_then(|()| environment.ok_or_else(windows::core::Error::empty)?.cast()));
      Ok(())
    }));
    let asked = CreateCoreWebView2EnvironmentWithOptions(
      None,
      &HSTRING::from(options.folder.as_path()),
      &ICoreWebView2EnvironmentOptions::from(set),
      &made,
    );
    if let Err(error) = asked {
      started(Err(error));
    }
    Ok(controller)
  }
}

fn started(environment: Result<ICoreWebView2Environment3>) {
  let waiting = HOST.with_borrow_mut(|host| {
    let Some(host) = host else { return Vec::new() };
    match environment {
      Ok(environment) => host.environment = Some(environment),
      Err(error) => host.failed = Some(error.message()),
    }
    std::mem::take(&mut host.waiting)
  });
  waiting.into_iter().for_each(|work| work());
}

fn when_started(work: Work) {
  let now = HOST.with_borrow_mut(|host| match host {
    Some(host) if host.environment.is_none() && host.failed.is_none() => {
      host.waiting.push(work);
      None
    }
    _ => Some(work),
  });
  if let Some(work) = now {
    work();
  }
}
