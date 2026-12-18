//! The extended styles of a window on Windows that winit has no word for: a tool window (`WS_EX_TOOLWINDOW`: no
//! button on the taskbar, not among the windows Alt+Tab goes through) and one that is never activated
//! (`WS_EX_NOACTIVATE`).
//!
//! winit sets a window's whole extended style each time one of its own flags changes (shown, maximized, given
//! the mouse or not), and with it would take these off. While the app asks for one of them the window is
//! subclassed, and each change of its extended style keeps it on. lurq takes off only what it put on, and leaves
//! alone a style the app set through the window's handle; winit does not: it sets the whole extended style from
//! its own flags whenever one of them changes, and a style of the app's it does not know is gone then. While the window
//! may not be activated, the subclass keeps it from being activated as it is shown or moved, which winit's
//! `ShowWindow(SW_SHOW)` does for a window made active.
//!
//! A window that lets the mouse through is made layered by winit (`WS_EX_LAYERED`, with `WS_EX_TRANSPARENT`), and
//! a layered window is given its layer here ([`give_layer`]): with none, the system shows no frame of it, or only
//! the one it had before it was hidden.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
  Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM},
  UI::{
    Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    WindowsAndMessaging::{
      GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
      SWP_NOZORDER, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, WINDOWPOS, WM_NCDESTROY,
      WM_STYLECHANGING, WM_WINDOWPOSCHANGING, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    },
  },
};
use winit::window::Window;

use crate::app::window::traits::WindowTraits;

/// The subclass's identifier among a window's subclasses.
const SUBCLASS_ID: usize = 0x6c75_7271;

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

/// `style` with the styles `wanted` on. A tool window loses `WS_EX_APPWINDOW`, which would put its button on the
/// taskbar all the same.
fn kept(style: u32, wanted: u32) -> u32 {
  let style = style | wanted;
  if wanted & WS_EX_TOOLWINDOW.0 != 0 {
    style & !WS_EX_APPWINDOW.0
  } else {
    style
  }
}

/// `style` as the change of the app's ways from `before` to `now` makes it: what `now` asks for on, and off what
/// lurq had put on for `before` and `now` no longer asks for.
fn changed(style: u32, before: &WindowTraits, now: &WindowTraits) -> u32 {
  let taken_off = wanted(before) & !wanted(now);
  kept(style & !taken_off, wanted(now))
}

/// Sets on the window the styles its ways ask for, as they changed from `before` to `now`, and keeps them there
/// through winit's changes. The taskbar's button is winit's to add and take away (`set_skip_taskbar`).
pub(super) fn keep(window: &Window, before: &WindowTraits, now: &WindowTraits) {
  let wanted = wanted(now);
  if wanted == 0 && self::wanted(before) == 0 {
    return;
  }
  let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|handle| handle.as_raw()) else {
    return;
  };
  let hwnd = HWND(handle.hwnd.get() as *mut _);
  // Safety: the window is winit's, alive, and of this thread, the loop's.
  unsafe {
    if wanted == 0 {
      let _ = RemoveWindowSubclass(hwnd, Some(keep_styles), SUBCLASS_ID);
    }
    // Made once; made again with the same identifier, the subclass is given what is wanted now.
    else if !SetWindowSubclass(hwnd, Some(keep_styles), SUBCLASS_ID, wanted as usize).as_bool() {
      tracing::warn!(target: "lurq::window", "the window's styles are not kept: it was not subclassed");
    }
    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let new = changed(style, before, now);
    if new == style {
      return;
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
  }
}

/// Gives a layered window its layer, all of it opaque: what it draws is shown as it draws it, its own alpha with
/// it. A window is layered while it lets the mouse through, and a layered window that was never given its layer
/// (`SetLayeredWindowAttributes` or `UpdateLayeredWindow`) is not drawn as it changes: it showed nothing, or, hidden
/// and shown again, the frame it had before it was hidden (#410). The layer is lost with `WS_EX_LAYERED`, which
/// winit takes off when the window takes the mouse again, so it is given each time the window is made to let the
/// mouse through.
pub(super) fn give_layer(window: &Window) {
  let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|handle| handle.as_raw()) else {
    return;
  };
  let hwnd = HWND(handle.hwnd.get() as *mut _);
  // Safety: the window is winit's, alive, and of this thread, the loop's.
  unsafe {
    if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 == 0 {
      return;
    }
    if let Err(error) = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) {
      tracing::warn!(target: "lurq::window", %error, "the layered window was not given its layer: it may not be seen");
    }
  }
}

/// The subclass: each change of the extended style keeps the styles its data says on, and a window that may not
/// be activated is not activated by being shown, moved or brought up.
unsafe extern "system" fn keep_styles(
  hwnd: HWND,
  message: u32,
  wparam: WPARAM,
  lparam: LPARAM,
  _id: usize,
  wanted: usize,
) -> LRESULT {
  let wanted = wanted as u32;
  // Safety: the system gives a style change its `STYLESTRUCT`, and a change of place its `WINDOWPOS`, to be changed
  // before they are made.
  unsafe {
    if message == WM_STYLECHANGING && wparam.0 as i32 == GWL_EXSTYLE.0 {
      let style = &mut *(lparam.0 as *mut STYLESTRUCT);
      style.styleNew = kept(style.styleNew, wanted);
    }
    if message == WM_WINDOWPOSCHANGING && wanted & WS_EX_NOACTIVATE.0 != 0 {
      let position = &mut *(lparam.0 as *mut WINDOWPOS);
      position.flags |= SWP_NOACTIVATE;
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

  fn skipping() -> WindowTraits {
    WindowTraits {
      skip_taskbar: true,
      ..WindowTraits::default()
    }
  }

  fn inactive() -> WindowTraits {
    WindowTraits {
      no_activate: true,
      ..WindowTraits::default()
    }
  }

  #[test]
  fn a_tool_window_has_no_button_on_the_taskbar() {
    let style = changed(WS_EX_APPWINDOW.0, &WindowTraits::default(), &skipping());
    assert_eq!(style, WS_EX_TOOLWINDOW.0);
  }

  #[test]
  fn what_winit_sets_keeps_the_styles_the_app_asked_for() {
    // winit sets a style of its own without them.
    assert_eq!(
      kept(WS_EX_APPWINDOW.0, wanted(&inactive())),
      WS_EX_APPWINDOW.0 | WS_EX_NOACTIVATE.0
    );
  }

  #[test]
  fn lurq_takes_off_only_what_it_put_on() {
    // The app asked lurq for no activation and took it back: it goes.
    let on = changed(0, &WindowTraits::default(), &inactive());
    assert_eq!(changed(on, &inactive(), &WindowTraits::default()), 0);
    // A style the app set through the window's handle, which lurq was never asked for: lurq leaves it, as the
    // app's other ways change.
    let own = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
    assert_eq!(changed(own, &WindowTraits::default(), &WindowTraits::default()), own);
    let on_top = WindowTraits {
      always_on_top: true,
      ..WindowTraits::default()
    };
    assert_eq!(changed(own, &WindowTraits::default(), &on_top), own);
  }
}
