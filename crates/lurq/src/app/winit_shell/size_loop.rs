//! The turns of the loop while the person holds a window by its edge or its title bar on Windows.
//!
//! The system runs a loop of its own then, inside the message that began it, until the window is let go of. winit's
//! loop has no turn meanwhile (`about_to_wait`): it passes on the windows' events and what wakes it from outside
//! (`user_event`), and nothing else. What the turns do was not done: a held window's animations stood still, its
//! timers did not fire and what other threads wrote was not shown, until the mouse moved, or for all that time.
//!
//! So each window is subclassed, to hear when that loop begins and ends. A timer of the window's wakes the shell
//! between the two, and the shell takes a turn for each wake ([`is_running`]).

use std::cell::Cell;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
  Foundation::{HWND, LPARAM, LRESULT, WPARAM},
  UI::{
    Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    WindowsAndMessaging::{
      KillTimer, PostMessageW, SetTimer, USER_TIMER_MINIMUM, WM_CANCELMODE, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE,
      WM_NCDESTROY, WM_TIMER,
    },
  },
};
use winit::window::Window;

use crate::app::window::WindowWaker;

/// The subclass's identifier among a window's subclasses.
const SUBCLASS_ID: usize = 0x6c75_7272;
/// The timer's identifier among a window's timers.
const TIMER_ID: usize = 0x6c75_7272;

thread_local! {
  /// The window the system's loop runs for on this thread, the shell's: one at a time.
  static HELD: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// Whether the system's loop of a move or a resize runs, and winit's has no turns.
pub(super) fn is_running() -> bool {
  HELD.get().is_some()
}

/// Ends the system's loop, as if the person let the window go: an app that is told to end meanwhile would end only
/// once they did, for winit looks whether it is to when its own loop goes on.
pub(super) fn let_go() {
  if let Some(hwnd) = HELD.get() {
    // SAFETY: a message with nothing in it, to a window of this thread.
    let _ = unsafe { PostMessageW(Some(hwnd), WM_CANCELMODE, WPARAM(0), LPARAM(0)) };
  }
}

/// Has `waker` called while `window` is moved or resized by the person.
pub(super) fn watch(window: &Window, waker: WindowWaker) {
  let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|handle| handle.as_raw()) else {
    return;
  };
  let hwnd = HWND(handle.hwnd.get() as *mut _);
  let waker = Box::into_raw(Box::new(waker));
  // SAFETY: the window is winit's, alive, and of this thread, the loop's. The waker is let go of with the window, or
  // here if the window does not take it.
  unsafe {
    if !SetWindowSubclass(hwnd, Some(size_loop), SUBCLASS_ID, waker as usize).as_bool() {
      drop(Box::from_raw(waker));
      tracing::warn!(target: "lurq::window", "the window was not subclassed: it stands still while it is held");
    }
  }
}

unsafe extern "system" fn size_loop(
  hwnd: HWND,
  message: u32,
  wparam: WPARAM,
  lparam: LPARAM,
  _id: usize,
  waker: usize,
) -> LRESULT {
  let waker = waker as *mut WindowWaker;
  // SAFETY: the waker is the box `watch` gave, which lives until the window's last message.
  unsafe {
    match message {
      WM_ENTERSIZEMOVE => {
        HELD.set(Some(hwnd));
        SetTimer(Some(hwnd), TIMER_ID, USER_TIMER_MINIMUM, None);
      }
      WM_TIMER if wparam.0 == TIMER_ID => {
        (*waker)();
        return LRESULT(0);
      }
      WM_EXITSIZEMOVE => {
        HELD.set(None);
        let _ = KillTimer(Some(hwnd), TIMER_ID);
      }
      WM_NCDESTROY => {
        // Closed while it was held: the system sends no end of it.
        if HELD.get() == Some(hwnd) {
          HELD.set(None);
          let _ = KillTimer(Some(hwnd), TIMER_ID);
        }
        let _ = RemoveWindowSubclass(hwnd, Some(size_loop), SUBCLASS_ID);
        drop(Box::from_raw(waker));
      }
      _ => {}
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
  }
}
