use windows::Win32::{
  Foundation::HWND,
  System::Threading::GetCurrentProcessId,
  UI::{
    Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
    WindowsAndMessaging::{
      EVENT_OBJECT_CLOAKED, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED,
      EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GA_ROOT, GetAncestor, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT,
    },
  },
};

use super::HOST;

/// Has each page look whether it is seen when a window of this process is minimized, hidden, or left on another
/// desktop, or comes back; and where it is when one is moved.
pub(super) struct Windows([HWINEVENTHOOK; 4]);

impl Windows {
  pub(super) fn watch() -> Self {
    let of = [
      (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
      (EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE),
      (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
      (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
    ];
    Self(of.map(|(first, last)| unsafe {
      SetWinEventHook(
        first,
        last,
        None,
        Some(told),
        GetCurrentProcessId(),
        0,
        WINEVENT_OUTOFCONTEXT,
      )
    }))
  }
}

impl Drop for Windows {
  fn drop(&mut self) {
    for hook in self.0 {
      let _ = unsafe { UnhookWinEvent(hook) };
    }
  }
}

extern "system" fn told(
  _hook: HWINEVENTHOOK,
  event: u32,
  window: HWND,
  object: i32,
  _child: i32,
  _thread: u32,
  _time: u32,
) {
  if object != OBJID_WINDOW.0 || unsafe { GetAncestor(window, GA_ROOT) } != window {
    return;
  }
  if event == EVENT_OBJECT_LOCATIONCHANGE {
    let pages: Vec<_> = HOST.with(|host| {
      let host = host.try_borrow().ok();
      host
        .iter()
        .flat_map(|host| host.iter())
        .flat_map(|host| host.pages.values().cloned())
        .collect()
    });
    return pages.iter().for_each(|page| page.settle());
  }
  HOST.with(|host| {
    if let Ok(host) = host.try_borrow() {
      let plans = host.iter().flat_map(|host| host.plans.values());
      plans.for_each(|plan| plan.of.bell.look());
    }
  });
}
