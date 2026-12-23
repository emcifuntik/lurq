use std::{
  any::Any,
  cell::{Cell, RefCell},
};

use webview2_com::{CreateCoreWebView2CompositionControllerCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::{
  System::{DispatcherQueue, DispatcherQueueHandler},
  Win32::{Foundation::HWND, UI::WindowsAndMessaging::PostQuitMessage},
  core::{Error, HSTRING, Interface, Result},
};

use super::HOST;
use crate::Profile;

fn options(environment: &ICoreWebView2Environment10, profile: &Profile) -> Result<ICoreWebView2ControllerOptions> {
  // One name is one profile, whichever kind it was first.
  let kind = if profile.is_kept() { "k" } else { "t" };
  unsafe {
    let options = environment.CreateCoreWebView2ControllerOptions()?;
    options.SetProfileName(&HSTRING::from(format!("{kind}-{}", profile.name())))?;
    options.SetIsInPrivateModeEnabled(!profile.is_kept())?;
    Ok(options)
  }
}

/// Makes a page's controller in `profile`, or says why there is none.
pub(super) fn controller(
  profile: &Profile,
  made: impl FnOnce(std::result::Result<ICoreWebView2CompositionController, String>) + 'static,
) {
  let host = HOST.with_borrow(|host| {
    let host = host.as_ref()?;
    Some((
      host
        .environment
        .clone()
        .ok_or_else(|| host.failed.clone().unwrap_or_default()),
      host.window,
    ))
  });
  let (environment, window) = match host {
    Some((Ok(environment), window)) => (environment, window),
    Some((Err(why), _)) => return made(Err(why)),
    None => return made(Err("the browser ended".into())),
  };
  let made = std::rc::Rc::new(std::cell::Cell::new(Some(made)));
  let told = std::rc::Rc::clone(&made);
  let tell = move |result: Result<ICoreWebView2CompositionController>| {
    MAKING.set(MAKING.get() - 1);
    // The browser was ended meanwhile, and would live on with this page.
    if ENDING.get() {
      if let Some(late) = result.ok().and_then(|late| late.cast().ok()) {
        close_later(late, ());
      }
      quit_when_none_is_made();
      return;
    }
    if let Some(made) = told.take() {
      made(result.map_err(|error| error.message()));
    }
  };
  MAKING.set(MAKING.get() + 1);
  if let Err(error) = ask(&environment, window, profile, tell) {
    MAKING.set(MAKING.get() - 1);
    if let Some(made) = made.take() {
      made(Err(error.message()));
    }
  }
}

fn ask(
  environment: &ICoreWebView2Environment3,
  window: HWND,
  profile: &Profile,
  tell: impl FnOnce(Result<ICoreWebView2CompositionController>) + 'static,
) -> Result<()> {
  let environment: ICoreWebView2Environment10 = environment.cast()?;
  let options = options(&environment, profile)?;
  let made = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |result, controller| {
    tell(result.and_then(|()| controller.ok_or_else(Error::empty)));
    Ok(())
  }));
  unsafe { environment.CreateCoreWebView2CompositionControllerWithOptions(window, &options, &made) }
}

/// With a profile's last page WebView2 forgets what is not on the disk: a temporary profile, the cookies of the
/// session. So an empty page is kept open for it.
pub(super) fn anchor(profile: &Profile, then: impl FnOnce() + 'static) {
  let needed = HOST.with_borrow(|host| {
    host
      .as_ref()
      .is_some_and(|host| !host.anchors.contains_key(profile) && !host.pages.values().any(|page| page.is_of(profile)))
  });
  if !needed {
    return then();
  }
  let of = profile.clone();
  controller(profile, move |made| {
    if let Some(controller) = made.ok().and_then(|made| made.cast::<ICoreWebView2Controller>().ok()) {
      let spare = HOST.with_borrow_mut(|host| match host {
        Some(host) => host.anchors.insert(of, controller),
        None => Some(controller),
      });
      if let Some(spare) = spare {
        close_later(spare, ());
      }
    }
    then();
  });
}

thread_local! {
  static MAKING: Cell<usize> = const { Cell::new(0) };
  static ENDING: Cell<bool> = const { Cell::new(false) };
  static CLOSING: RefCell<Vec<(ICoreWebView2Controller, Box<dyn Any>)>> = const { RefCell::new(Vec::new()) };
}

/// A controller closed in a call of its own handlers takes the program down. `with` is let go of after it.
pub(super) fn close_later(controller: ICoreWebView2Controller, with: impl Any) {
  CLOSING.with_borrow_mut(|closing| closing.push((controller, Box::new(with))));
  let close = DispatcherQueueHandler::new(|| {
    for (controller, with) in CLOSING.take() {
      let _ = unsafe { controller.Close() };
      drop(with);
    }
    Ok(())
  });
  let _ = DispatcherQueue::GetForCurrentThread().and_then(|queue| queue.TryEnqueue(&close));
}

/// Ends the thread's loop, after the pages still being made.
pub(super) fn end() {
  ENDING.set(true);
  quit_when_none_is_made();
}

fn quit_when_none_is_made() {
  if MAKING.get() == 0 {
    // After what is in the queue: a page to be closed.
    let quit = DispatcherQueueHandler::new(|| {
      unsafe { PostQuitMessage(0) };
      Ok(())
    });
    let _ = DispatcherQueue::GetForCurrentThread().and_then(|queue| queue.TryEnqueue(&quit));
  }
}
