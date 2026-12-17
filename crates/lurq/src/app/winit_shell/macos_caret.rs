//! The focused text input's caret as an accessibility element on macOS, so other processes can find it.
//!
//! A Mac has no system caret: a tool that follows the text cursor (a keyboard layout's badge, Zoom's "follow
//! keyboard focus", a screen reader) asks the Accessibility API instead, for the app's focused element
//! (`AXFocusedUIElement`), its selection (`AXSelectedTextRange`) and that range's bounds on the screen
//! (`AXBoundsForRange`). lurq paints its text inputs itself into one view, which says nothing of them, so the
//! answer was the window's view and no caret.
//!
//! So the window's view is made to answer for the focused text input: while one that takes composition has focus
//! (the input the input method's candidate window follows, [`super::ime::ImeSync`]), the view's focused element
//! is an element of a text area at the input's box, whose every range is at the caret. Its text, and the ranges of
//! its characters, are not told: as on Windows, where a hidden system caret does the same, a full accessibility
//! tree is a piece of its own.
//!
//! winit's view is winit's class, so the view is given a subclass of its class, made at run time, that adds the
//! answer (as AccessKit's adapter does to the same view); the element is kept with the view, and the subclass
//! finds it there.

use std::{
  cell::Cell,
  ffi::{CString, c_void},
  ptr,
};

use objc2::{
  DefinedClass, MainThreadMarker, MainThreadOnly, define_class, ffi, msg_send,
  rc::{Retained, Weak},
  runtime::{AnyClass, AnyObject, ClassBuilder, Sel},
  sel,
};
use objc2_app_kit::{
  NSAccessibility, NSAccessibilityElement, NSAccessibilityFocusedUIElementChangedNotification,
  NSAccessibilityNotificationName, NSAccessibilityPostNotification, NSAccessibilitySelectedTextChangedNotification,
  NSAccessibilityTextAreaRole,
};
use objc2_foundation::{NSInteger, NSObject, NSPoint, NSRange, NSRect, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::app::events::ImeCursorArea;

/// The start of the name of every subclass made here, by which a view's class is known to be one.
const SUBCLASS_PREFIX: &str = "LurqAccessible";

/// The key the element is kept with on its view: the address of this static.
static ELEMENT_KEY: u8 = 0;

/// Where the focused input and its caret are, in points from the top-left corner of the window's view (which is
/// flipped, so its own coordinates).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CaretPlace {
  pub caret: NSRect,
  pub field: NSRect,
}

impl CaretPlace {
  /// The caret `area` and the input's `field` (x, y, width, height), in logical pixels of the window, which are
  /// the view's points. With no box, the input is taken to be its caret. The caret is never empty: a range's
  /// bounds of no size are taken by some tools for none.
  pub(super) fn new(area: ImeCursorArea, field: Option<(f32, f32, f32, f32)>) -> Self {
    let rect = |x: f32, y: f32, width: f32, height: f32| {
      NSRect::new(
        NSPoint::new(f64::from(x), f64::from(y)),
        NSSize::new(f64::from(width).max(1.0), f64::from(height).max(1.0)),
      )
    };
    let caret = rect(area.x, area.y, area.width, area.height);
    let field = field.map_or(caret, |(x, y, width, height)| rect(x, y, width, height));
    Self { caret, field }
  }
}

/// What the element of a view says while it stands for an input.
pub(super) struct CaretIvars {
  view: Weak<AnyObject>,
  place: Cell<Option<CaretPlace>>,
}

define_class!(
  /// The focused text input of a window, as the Accessibility API sees it.
  #[unsafe(super(NSAccessibilityElement, NSObject))]
  #[thread_kind = MainThreadOnly]
  #[name = "LurqCaretElement"]
  #[ivars = CaretIvars]
  pub(super) struct CaretElement;

  impl CaretElement {
    #[unsafe(method(isAccessibilityElement))]
    fn is_accessibility_element(&self) -> bool {
      true
    }

    #[unsafe(method(isAccessibilityFocused))]
    fn is_accessibility_focused(&self) -> bool {
      self.ivars().place.get().is_some()
    }

    #[unsafe(method_id(accessibilityParent))]
    fn accessibility_parent(&self) -> Option<Retained<AnyObject>> {
      self.ivars().view.load()
    }

    #[unsafe(method(accessibilityFrame))]
    fn accessibility_frame(&self) -> NSRect {
      self.on_screen(|place| place.field)
    }

    /// Every range is at the caret: the characters' places are not told.
    #[unsafe(method(accessibilityFrameForRange:))]
    fn accessibility_frame_for_range(&self, _range: NSRange) -> NSRect {
      self.on_screen(|place| place.caret)
    }

    /// The caret, with nothing selected: the tools that follow it ask the bounds of this.
    #[unsafe(method(accessibilitySelectedTextRange))]
    fn accessibility_selected_text_range(&self) -> NSRange {
      NSRange::new(0, 0)
    }

    #[unsafe(method(accessibilityInsertionPointLineNumber))]
    fn accessibility_insertion_point_line_number(&self) -> NSInteger {
      0
    }
  }
);

impl CaretElement {
  fn new(view: &AnyObject, mtm: MainThreadMarker) -> Retained<Self> {
    let this = Self::alloc(mtm).set_ivars(CaretIvars {
      view: Weak::new(view),
      place: Cell::new(None),
    });
    // SAFETY: `init` is `NSAccessibilityElement`'s designated initializer.
    let this: Retained<Self> = unsafe { msg_send![super(this), init] };
    // SAFETY: the role is a constant of AppKit's.
    this.setAccessibilityRole(Some(unsafe { NSAccessibilityTextAreaRole }));
    this
  }

  /// A rect of `place`, in points of the screen (whose origin is at its bottom-left corner), where the view is
  /// now: a window moved since the caret was placed moves it too. Zero once the view is gone or out of its window.
  fn on_screen(&self, rect: impl Fn(CaretPlace) -> NSRect) -> NSRect {
    let (Some(place), Some(view)) = (self.ivars().place.get(), self.ivars().view.load()) else {
      return NSRect::ZERO;
    };
    // SAFETY: `view` is a live `NSView`, asked on the main thread, where accessibility asks its elements.
    unsafe {
      let window: *mut AnyObject = msg_send![&*view, window];
      if window.is_null() {
        return NSRect::ZERO;
      }
      let in_window: NSRect = msg_send![&*view, convertRect: rect(place), toView: ptr::null_mut::<AnyObject>()];
      msg_send![window, convertRectToScreen: in_window]
    }
  }
}

/// The element of a window's view, once the view has been made to answer for it.
#[derive(Default)]
pub(super) struct MacosCaret {
  element: Option<Retained<CaretElement>>,
  held: Option<CaretPlace>,
}

impl MacosCaret {
  /// Makes the window's view say that its focused element is a text input at `place`, or, when `place` is `None`,
  /// that it has none of its own. Does nothing when it already says so; tells the Accessibility API of a change.
  pub(super) fn follow(&mut self, window: &Window, place: Option<CaretPlace>) {
    if place == self.held {
      return;
    }
    let (Some(view), Some(mtm)) = (ns_view(window), MainThreadMarker::new()) else {
      return;
    };
    // A window with no text input focused yet is left as it is.
    if self.element.is_none() && place.is_none() {
      return;
    }
    // SAFETY: `view` is the live view winit gave out, on the main thread.
    let view = unsafe { &*view };
    let element = self.element.get_or_insert_with(|| attach(view, mtm)).clone();
    let had = self.held.is_some();
    element.ivars().place.set(place);
    self.held = place;
    // SAFETY: the notifications are AppKit's constants, posted for an element of this app on the main thread.
    unsafe {
      match (had, place.is_some()) {
        (false, true) => post(&element, NSAccessibilityFocusedUIElementChangedNotification),
        (true, true) => post(&element, NSAccessibilitySelectedTextChangedNotification),
        // The focus is the view's again.
        _ => post(view, NSAccessibilityFocusedUIElementChangedNotification),
      }
    }
  }
}

impl Drop for MacosCaret {
  fn drop(&mut self) {
    // A tool may hold the element after its window is gone: it stands for nothing any more.
    if let Some(element) = &self.element {
      element.ivars().place.set(None);
    }
  }
}

fn post(element: &AnyObject, notification: &NSAccessibilityNotificationName) {
  // SAFETY: `element` is an accessibility element (the view or one of its own).
  unsafe { NSAccessibilityPostNotification(element, notification) };
}

/// Gives `view` the subclass of its class that answers for its element, and keeps a new element with it.
fn attach(view: &AnyObject, mtm: MainThreadMarker) -> Retained<CaretElement> {
  let element = CaretElement::new(view, mtm);
  let view_ptr = ptr::from_ref(view).cast_mut();
  // SAFETY: `view` is a live object; the subclass adds methods only, so it has the class's ivars and size; the
  // element is retained by the view for as long as the view lives.
  unsafe {
    let class = &*ffi::object_getClass(view);
    if let Some(subclass) = subclass_of(class) {
      ffi::object_setClass(view_ptr, subclass);
    }
    ffi::objc_setAssociatedObject(
      view_ptr,
      ptr::from_ref(&ELEMENT_KEY).cast::<c_void>(),
      Retained::as_ptr(&element).cast_mut().cast::<AnyObject>(),
      ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
    );
  }
  element
}

/// The subclass of `class` that answers for the element its views keep: made once for each class, and `None`
/// when `class` is one already or cannot be subclassed.
fn subclass_of(class: &'static AnyClass) -> Option<&'static AnyClass> {
  if is_ours(class) {
    return None;
  }
  let name = CString::new(format!("{SUBCLASS_PREFIX}{}", class.name().to_string_lossy())).ok()?;
  if let Some(existing) = AnyClass::get(&name) {
    return Some(existing);
  }
  let mut builder = ClassBuilder::new(&name, class)?;
  // SAFETY: the method's types are those of `-[NSView accessibilityFocusedUIElement]`.
  unsafe {
    builder.add_method(
      sel!(accessibilityFocusedUIElement),
      focused_ui_element as unsafe extern "C-unwind" fn(_, _) -> _,
    );
  }
  Some(builder.register())
}

fn is_ours(class: &AnyClass) -> bool {
  class.name().to_bytes().starts_with(SUBCLASS_PREFIX.as_bytes())
}

/// `-accessibilityFocusedUIElement` of a view with an element: the element while it stands for an input, and the
/// view's own answer otherwise.
unsafe extern "C-unwind" fn focused_ui_element(this: &AnyObject, _cmd: Sel) -> *mut AnyObject {
  // SAFETY: the key is the one the element is kept with; what is kept under it is a `CaretElement`, which the view
  // retains, so it outlives this answer.
  unsafe {
    let kept = ffi::objc_getAssociatedObject(this, ptr::from_ref(&ELEMENT_KEY).cast::<c_void>());
    let element = kept.cast::<CaretElement>().as_ref();
    if let Some(element) = element.filter(|element| element.ivars().place.get().is_some()) {
      return ptr::from_ref(element).cast_mut().cast();
    }
    // The class above ours: another subclass may have been laid over ours since.
    let mut class = this.class();
    while !is_ours(class) {
      let Some(superclass) = class.superclass() else {
        return ptr::null_mut();
      };
      class = superclass;
    }
    let Some(superclass) = class.superclass() else {
      return ptr::null_mut();
    };
    msg_send![super(this, superclass), accessibilityFocusedUIElement]
  }
}

fn ns_view(window: &Window) -> Option<*const AnyObject> {
  let handle = window.window_handle().ok()?;
  let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
    return None;
  };
  Some(handle.ns_view.as_ptr().cast::<AnyObject>())
}

#[cfg(test)]
#[path = "macos_caret_tests.rs"]
mod tests;
