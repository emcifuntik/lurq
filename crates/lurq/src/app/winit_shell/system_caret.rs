//! A hidden Win32 system caret at the focused text input's caret, so other
//! processes can find it.
//!
//! lurq paints its caret itself, so without this a window has no caret the
//! system knows of: `GetGUIThreadInfo` (`hwndCaret`, `rcCaret`) and MSAA's
//! `OBJID_CARET` find nothing, and the tools that follow the text cursor (the
//! Magnifier, a keyboard layout's indicator) fall back to the pointer. The
//! caret is never shown: Windows keeps a hidden caret's place and reports it
//! all the same.
//!
//! A thread has one caret, so the window holds it only while it has focus and
//! a text input that takes composition has focus in it: the same input the
//! input method's candidate window follows ([`super::ime::ImeSync`]).

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
  Foundation::HWND,
  System::Threading::GetCurrentThreadId,
  UI::{
    Accessibility::NotifyWinEvent,
    WindowsAndMessaging::{
      CHILDID_SELF, CreateCaret, DestroyCaret, EVENT_OBJECT_LOCATIONCHANGE, GUITHREADINFO, GetGUIThreadInfo,
      OBJID_CARET, SetCaretPos,
    },
  },
};
use winit::window::Window;

use crate::app::events::ImeCursorArea;

/// A caret's rectangle in physical pixels of the window's client area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CaretRect {
  pub x: i32,
  pub y: i32,
  pub width: i32,
  pub height: i32,
}

impl CaretRect {
  /// `area`, in logical pixels, at the window's `scale`; at least a pixel
  /// wide and high, as `CreateCaret` takes no empty caret.
  pub(super) fn physical(area: ImeCursorArea, scale: f64) -> Self {
    let px = |v: f32| (f64::from(v) * scale).round() as i32;
    Self {
      x: px(area.x),
      y: px(area.y),
      width: px(area.width).max(1),
      height: px(area.height).max(1),
    }
  }
}

/// The system caret this window holds, if any.
#[derive(Default)]
pub(super) struct SystemCaret {
  held: Option<CaretRect>,
}

impl SystemCaret {
  /// Puts the window's system caret at `area` (logical pixels), creating it
  /// when its size changes, or takes it away when `area` is `None`. Does
  /// nothing when the caret is already there.
  pub(super) fn follow(&mut self, window: &Window, area: Option<ImeCursorArea>) {
    let want = area.map(|area| CaretRect::physical(area, window.scale_factor()));
    if want == self.held {
      return;
    }
    let Some(hwnd) = hwnd(window) else {
      self.held = None;
      return;
    };
    let Some(rect) = want else {
      release(hwnd);
      self.held = None;
      return;
    };
    // SAFETY: `hwnd` is the live window winit gave out, and this runs on the
    // event loop's thread, which owns it: the thread a caret belongs to.
    unsafe {
      let resized = self
        .held
        .is_none_or(|held| (held.width, held.height) != (rect.width, rect.height));
      // `CreateCaret` takes the thread's caret from another window, so a
      // window that has gained focus takes it back; never `ShowCaret`.
      if resized && CreateCaret(hwnd, None, rect.width, rect.height).is_err() {
        self.held = None;
        return;
      }
      if SetCaretPos(rect.x, rect.y).is_err() {
        self.held = None;
        return;
      }
      // For the tools that wait on WinEvents (the Magnifier) rather than ask:
      // the system raises none for a caret that is not shown.
      NotifyWinEvent(EVENT_OBJECT_LOCATIONCHANGE, hwnd, OBJID_CARET.0, CHILDID_SELF as i32);
    }
    self.held = Some(rect);
  }
}

/// Destroys the thread's caret if `hwnd` holds it: another window of the
/// thread may have taken it since (a window gaining focus can be told so
/// before the one that lost it).
fn release(hwnd: HWND) {
  let mut info = GUITHREADINFO {
    cbSize: size_of::<GUITHREADINFO>() as u32,
    ..Default::default()
  };
  // SAFETY: `info` outlives the call and its size is set; this thread is the
  // one whose caret is read and destroyed.
  unsafe {
    if GetGUIThreadInfo(GetCurrentThreadId(), &mut info).is_ok() && info.hwndCaret == hwnd {
      let _ = DestroyCaret();
    }
  }
}

fn hwnd(window: &Window) -> Option<HWND> {
  let handle = window.window_handle().ok()?;
  let RawWindowHandle::Win32(handle) = handle.as_raw() else {
    return None;
  };
  let hwnd = HWND(handle.hwnd.get() as *mut _);
  (!hwnd.is_invalid()).then_some(hwnd)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_caret_is_in_physical_pixels_of_the_client_area() {
    let area = ImeCursorArea {
      x: 10.4,
      y: 20.0,
      width: 1.0,
      height: 18.0,
    };
    assert_eq!(
      CaretRect::physical(area, 1.5),
      CaretRect {
        x: 16,
        y: 30,
        width: 2,
        height: 27
      }
    );
  }

  #[test]
  fn a_caret_is_never_empty() {
    let area = ImeCursorArea {
      x: 0.0,
      y: 0.0,
      width: 0.0,
      height: 0.0,
    };
    let rect = CaretRect::physical(area, 1.0);
    assert_eq!((rect.width, rect.height), (1, 1));
  }
}
