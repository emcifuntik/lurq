//! The extended styles of a window on Windows that winit has no word for: a tool window (`WS_EX_TOOLWINDOW`: no
//! button on the taskbar, not among the windows Alt+Tab goes through) and one that is never activated
//! (`WS_EX_NOACTIVATE`).
//!
//! winit sets a window's whole extended style each time one of its own flags changes (shown, maximized, given
//! the mouse or not), and with it would take these off. The window is subclassed, and each change of its
//! extended style, winit's or the system's, keeps them as the app last said.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
  Foundation::{HWND, LPARAM, LRESULT, WPARAM},
  UI::{
    Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    WindowsAndMessaging::{
      GWL_EXSTYLE, GetWindowLongPtrW, IsWindowVisible, STYLESTRUCT, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED,
      SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_NCDESTROY,
      WM_STYLECHANGING, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    },
  },
};
use winit::window::Window;

use crate::app::window::traits::WindowTraits;

/// The subclass's identifier among a window's subclasses.
const SUBCLASS_ID: usize = 0x6c75_7271;
/// The styles kept here: each is on or off as the app said.
const KEPT: u32 = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;

/// The kept styles `traits` asks for.
fn wanted(traits: &WindowTraits) -> u32 {
  let mut styles = 0;
  if traits.skip_taskbar {
    styles |= WS_EX_TOOLWINDOW.0;
  }
  if traits.no_activate {
    styles |= WS_EX_NOACTIVATE.0;
  }
  styles
}

/// `style` with the kept styles as `wanted` says. A tool window loses `WS_EX_APPWINDOW`, which would put its button
/// on the taskbar all the same.
fn adjusted(style: u32, wanted: u32) -> u32 {
  let style = (style & !KEPT) | wanted;
  if wanted & WS_EX_TOOLWINDOW.0 != 0 {
    style & !WS_EX_APPWINDOW.0
  } else {
    style
  }
}

/// Sets the kept styles `traits` asks for on the window, and keeps them there through winit's changes.
pub(super) fn keep(window: &Window, traits: &WindowTraits) {
  let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|handle| handle.as_raw()) else {
    return;
  };
  let hwnd = HWND(handle.hwnd.get() as *mut _);
  let wanted = wanted(traits);
  // Safety: the window is winit's, alive, and of this thread, the loop's.
  unsafe {
    // Made once; made again with the same identifier, the subclass is given what is wanted now.
    if !SetWindowSubclass(hwnd, Some(keep_styles), SUBCLASS_ID, wanted as usize).as_bool() {
      tracing::warn!(target: "lurq::window", "the window's styles are not kept: it was not subclassed");
    }
    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let new = adjusted(style, wanted);
    if new == style {
      return;
    }
    // The taskbar reads whether a window has a button as the window is shown.
    let shown_again = (style ^ new) & (WS_EX_TOOLWINDOW.0 | WS_EX_APPWINDOW.0) != 0 && IsWindowVisible(hwnd).as_bool();
    if shown_again {
      let _ = ShowWindow(hwnd, SW_HIDE);
    }
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new as isize);
    let _ = SetWindowPos(
      hwnd,
      None,
      0,
      0,
      0,
      0,
      SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
    if shown_again {
      let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
  }
}

/// The subclass: each change of the extended style keeps the styles its data says.
unsafe extern "system" fn keep_styles(
  hwnd: HWND,
  message: u32,
  wparam: WPARAM,
  lparam: LPARAM,
  _id: usize,
  wanted: usize,
) -> LRESULT {
  // Safety: the system gives a style change its `STYLESTRUCT`, to be changed before the style is set.
  unsafe {
    if message == WM_STYLECHANGING && wparam.0 as i32 == GWL_EXSTYLE.0 {
      let style = &mut *(lparam.0 as *mut STYLESTRUCT);
      style.styleNew = adjusted(style.styleNew, wanted as u32);
    }
    if message == WM_NCDESTROY {
      let _ = RemoveWindowSubclass(hwnd, Some(keep_styles), SUBCLASS_ID);
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_tool_window_has_no_button_on_the_taskbar() {
    let traits = WindowTraits {
      skip_taskbar: true,
      ..WindowTraits::default()
    };
    let style = adjusted(WS_EX_APPWINDOW.0, wanted(&traits));
    assert_eq!(style, WS_EX_TOOLWINDOW.0);
  }

  #[test]
  fn what_winit_sets_keeps_the_styles_the_app_said() {
    let traits = WindowTraits {
      no_activate: true,
      ..WindowTraits::default()
    };
    // winit sets a style of its own without them.
    let style = adjusted(WS_EX_APPWINDOW.0, wanted(&traits));
    assert_eq!(style, WS_EX_APPWINDOW.0 | WS_EX_NOACTIVATE.0);
    // And the app taking them off takes them off.
    assert_eq!(adjusted(style, wanted(&WindowTraits::default())), WS_EX_APPWINDOW.0);
  }
}
