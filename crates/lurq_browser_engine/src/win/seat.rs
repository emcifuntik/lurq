use std::{cell::Cell, sync::Arc};

use windows::{
  Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
      DestroyWindow, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
      WS_POPUP,
    },
  },
  core::Result,
};

use super::spoken::Spoken;

/// A window never shown, kept where the page is on the screen: what WebView2 opens by itself, a `<select>`'s list among
/// them, is placed by its parent window.
pub(super) struct Seat {
  pub(super) window: HWND,
  at: Cell<(i32, i32)>,
}

impl Seat {
  pub(super) fn new(spoken: &Arc<Spoken>) -> Result<Self> {
    Ok(Self {
      window: spoken.seat(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, WS_POPUP)?,
      at: Cell::new((0, 0)),
    })
  }

  pub(super) fn at(&self) -> (i32, i32) {
    self.at.get()
  }

  /// Whether it was elsewhere.
  pub(super) fn go(&self, to: (i32, i32)) -> bool {
    if self.at.replace(to) == to {
      return false;
    }
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    unsafe { SetWindowPos(self.window, None, to.0, to.1, 0, 0, flags) }.is_ok()
  }
}

impl Drop for Seat {
  fn drop(&mut self) {
    let _ = unsafe { DestroyWindow(self.window) };
  }
}
