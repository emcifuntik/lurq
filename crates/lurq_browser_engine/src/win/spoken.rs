//! A page among what UI Automation finds in the window that shows it.
//!
//! The browser tells a page by itself, in windows of its own that hang from the page's `Seat`. A window of one pixel in
//! the app's says that the seat is within it, and the seat says the same. Each belongs to its own thread: as parent and
//! child they would have Windows tie the input of the two threads together.

use std::{
  collections::BTreeMap,
  sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicIsize, Ordering},
  },
};

use windows::{
  Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    System::{Com::SAFEARRAY, LibraryLoader::GetModuleHandleW, Variant::VARIANT},
    UI::{
      Accessibility::*,
      WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowRect, PostMessageW, RegisterClassW, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_CLOSE, WM_DESTROY, WM_GETOBJECT, WM_NCDESTROY, WNDCLASSW, WS_CHILD, WS_DISABLED,
        WS_EX_NOPARENTNOTIFY, WS_EX_TRANSPARENT, WS_VISIBLE,
      },
    },
  },
  core::{Error, IUnknown, Result, implement, w},
};

use super::Page;

/// The windows that answer, each of its page.
static OF: Mutex<BTreeMap<isize, Weak<Spoken>>> = Mutex::new(BTreeMap::new());

fn page_of(window: HWND) -> Option<Arc<Spoken>> {
  OF.lock().unwrap().get(&(window.0 as isize))?.upgrade()
}

/// The two windows a page is told through, by their numbers: each is of another thread.
#[derive(Default)]
pub(super) struct Spoken {
  seat: AtomicIsize,
  place: AtomicIsize,
  pub(super) size: Mutex<(u32, u32)>,
}

fn window(of: &AtomicIsize) -> Option<HWND> {
  let window = of.load(Ordering::Relaxed);
  (window != 0).then_some(HWND(window as _))
}

impl Spoken {
  /// The window the browser hangs from: a page's `Seat`.
  pub(super) fn seat(self: &Arc<Self>, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE) -> Result<HWND> {
    let seat = create(self, ex, style, None)?;
    self.seat.store(seat.0 as isize, Ordering::Relaxed);
    Ok(seat)
  }

  /// What one of the two answers for itself, where the page is shown.
  fn told(self: &Arc<Self>, of: HWND) -> Option<IRawElementProviderSimple> {
    let place = window(&self.place)?;
    Some(self.part(of != place).into())
  }

  fn part(self: &Arc<Self>, is_seat: bool) -> Told {
    Told {
      of: Arc::clone(self),
      is_seat,
    }
  }
}

/// A page stands in a window of the app's for what reads the screen to a person: it is found there for as long as this
/// lives.
pub struct InWindow {
  window: isize,
  of: Arc<Spoken>,
}

impl InWindow {
  /// Called on the window's own thread. `None` where the window is no more.
  pub fn new(page: &Page, window: isize) -> Option<Self> {
    let of = Arc::clone(&page.0.spoken);
    let parent = Some(HWND(window as _));
    // Disabled, it leaves the pointer to the app's window.
    let style = WS_CHILD | WS_VISIBLE | WS_DISABLED;
    let place = create(&of, WS_EX_NOPARENTNOTIFY | WS_EX_TRANSPARENT, style, parent).ok()?;
    let window = place.0 as isize;
    of.place.store(window, Ordering::Relaxed);
    Some(Self { window, of })
  }
}

impl Drop for InWindow {
  fn drop(&mut self) {
    let place = HWND(self.window as _);
    // It went with the app's window, where that went first.
    if page_of(place).is_some_and(|of| Arc::ptr_eq(&of, &self.of)) && unsafe { DestroyWindow(place) }.is_err() {
      let _ = unsafe { PostMessageW(Some(place), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
  }
}

/// One of no size is not looked at by UI Automation.
fn create(of: &Arc<Spoken>, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, parent: Option<HWND>) -> Result<HWND> {
  let name = w!("lurq web page");
  let made = unsafe {
    let module = GetModuleHandleW(None)?.into();
    // Refused where it is there already.
    RegisterClassW(&WNDCLASSW {
      lpfnWndProc: Some(answers),
      lpszClassName: name,
      hInstance: module,
      ..Default::default()
    });
    CreateWindowExW(ex, name, None, style, 0, 0, 1, 1, parent, None, Some(module), None)?
  };
  OF.lock().unwrap().insert(made.0 as isize, Arc::downgrade(of));
  Ok(made)
}

unsafe extern "system" fn answers(of: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
  match message {
    WM_GETOBJECT if l.0 as i32 == UiaRootObjectId => {
      if let Some(told) = page_of(of).and_then(|page| page.told(of)) {
        return unsafe { UiaReturnRawElementProvider(of, w, l, &told) };
      }
    }
    // Lets go of what was given for the window.
    WM_DESTROY => drop(unsafe { UiaReturnRawElementProvider(of, WPARAM(0), LPARAM(0), None) }),
    WM_NCDESTROY => {
      let page = OF
        .lock()
        .unwrap()
        .remove(&(of.0 as isize))
        .and_then(|page| page.upgrade());
      if let Some(page) = page {
        for window in [&page.place, &page.seat] {
          let _ = window.compare_exchange(of.0 as isize, 0, Ordering::Relaxed, Ordering::Relaxed);
        }
      }
    }
    _ => {}
  }
  unsafe { DefWindowProcW(of, message, w, l) }
}

/// The page's place in the app's window; or the seat, as what is within that place. What is in the seat, UI Automation
/// finds by its windows.
#[implement(
  IRawElementProviderSimple,
  IRawElementProviderFragment,
  IRawElementProviderFragmentRoot
)]
struct Told {
  of: Arc<Spoken>,
  is_seat: bool,
}

/// What COM is told where there is none.
fn nothing() -> Error {
  Error::empty()
}

#[allow(non_upper_case_globals, reason = "the names of UI Automation")]
impl IRawElementProviderSimple_Impl for Told_Impl {
  fn ProviderOptions(&self) -> Result<ProviderOptions> {
    Ok(match self.is_seat {
      true => ProviderOptions_ServerSideProvider | ProviderOptions_OverrideProvider,
      false => ProviderOptions_ServerSideProvider,
    })
  }

  fn GetPatternProvider(&self, _pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
    Err(nothing())
  }

  /// Both are steps on the way to the page, and nothing to stop at.
  fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
    Ok(match property {
      UIA_ControlTypePropertyId => VARIANT::from(UIA_PaneControlTypeId.0),
      UIA_IsEnabledPropertyId => true.into(),
      UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId | UIA_IsOffscreenPropertyId => false.into(),
      _ => VARIANT::default(),
    })
  }

  fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
    let of = if self.is_seat { &self.of.seat } else { &self.of.place };
    unsafe { UiaHostProviderFromHwnd(window(of).ok_or_else(nothing)?) }
  }
}

#[allow(non_upper_case_globals, reason = "the names of UI Automation")]
impl IRawElementProviderFragment_Impl for Told_Impl {
  fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
    match direction {
      NavigateDirection_Parent if self.is_seat => Ok(self.of.part(false).into()),
      NavigateDirection_FirstChild | NavigateDirection_LastChild if !self.is_seat => Ok(self.of.part(true).into()),
      _ => Err(nothing()),
    }
  }

  /// The windows' own.
  fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
    Ok(std::ptr::null_mut())
  }

  fn BoundingRectangle(&self) -> Result<UiaRect> {
    let mut at = RECT::default();
    if let Some(seat) = window(&self.of.seat) {
      unsafe { GetWindowRect(seat, &mut at) }?;
    }
    let (width, height) = *self.of.size.lock().unwrap();
    Ok(UiaRect {
      left: at.left.into(),
      top: at.top.into(),
      width: width.into(),
      height: height.into(),
    })
  }

  fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
    Ok(std::ptr::null_mut())
  }

  fn SetFocus(&self) -> Result<()> {
    Ok(())
  }

  fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
    Ok(self.of.part(false).into())
  }
}

impl IRawElementProviderFragmentRoot_Impl for Told_Impl {
  fn ElementProviderFromPoint(&self, _x: f64, _y: f64) -> Result<IRawElementProviderFragment> {
    Err(nothing())
  }

  fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
    Err(nothing())
  }
}
