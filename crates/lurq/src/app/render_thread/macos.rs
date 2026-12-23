//! What the render thread needs of macOS: when a window's display takes a frame, and what a thread that AppKit does
//! not run has to do for itself.
//!
//! A frame starts when the display can take it (see the module above). On Windows the swapchain says when that is;
//! a `CAMetalLayer` does not, but by keeping whoever asks it for a drawable waiting, and that wait cannot be cut
//! short for another window's frame. So the display is listened to instead: a `CADisplayLink` of the window's view
//! fires once for each refresh, and the first after a frame was presented is the one that took it. AppKit keeps the
//! link on the display the window is on, at its rate, and stops it while the window cannot be seen.
//!
//! A drawable's `presentedTime` and its handler tell of the frame too late to start the next by: the frame is on the
//! display then, two refreshes after the window server took it.
use std::{cell::Cell, sync::Arc};

use objc2::{
  AllocAnyThread, DefinedClass, MainThreadMarker, define_class, msg_send,
  rc::Retained,
  runtime::{AnyObject, Bool, NSObject},
  sel,
};
use raw_window_handle::{RawWindowHandle, WindowHandle};

use super::Window;
#[cfg(feature = "wgpu")]
use crate::app::window_layer::WindowLayer;

/// How many refreshes the link still fires for after the last frame. Started again, it takes a refresh or two to fire
/// first, which would put off the second frame of a window that draws in fits and starts.
const IDLE_REFRESHES: u32 = 30;

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
  static NSRunLoopCommonModes: &'static AnyObject;
}

struct Refreshed {
  window: Arc<Window>,
  /// How many refreshes went by since a frame was last handed over.
  idle: Cell<u32>,
}

define_class!(
  // SAFETY: `NSObject` asks nothing of what is made of it, and there is no `Drop`.
  #[unsafe(super(NSObject))]
  #[ivars = Refreshed]
  struct Target;

  impl Target {
    // SAFETY: the signature of a display link's selector.
    #[unsafe(method(lurqRefreshed:))]
    fn refreshed(&self, link: &AnyObject) {
      let this = self.ivars();
      this.window.slot_ready();
      this.idle.set(this.idle.get() + 1);
      if this.idle.get() >= IDLE_REFRESHES {
        // SAFETY: on the main thread, whose run loop the link is on.
        let _: () = unsafe { msg_send![link, setPaused: true] };
      }
    }
  }
);

/// The refreshes of the display a window is on. Main thread only, as the window is.
struct DisplayLink {
  link: Retained<AnyObject>,
  target: Retained<Target>,
}

impl DisplayLink {
  /// None before macOS 14, whose views have no link, and for a window of another kind than AppKit's: a window is
  /// then ready as soon as its frame is presented.
  fn new(handle: WindowHandle<'_>, window: &Arc<Window>, _main: MainThreadMarker) -> Option<Self> {
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
      return None;
    };
    let target = Target::alloc().set_ivars(Refreshed {
      window: window.clone(),
      idle: Cell::new(0),
    });
    // SAFETY: on the main thread, and the view is alive while its handle is borrowed. The link holds its target.
    unsafe {
      let target: Retained<Target> = msg_send![super(target), init];
      let view: &AnyObject = handle.ns_view.cast::<AnyObject>().as_ref();
      let has_link: Bool = msg_send![view, respondsToSelector: sel!(displayLinkWithTarget:selector:)];
      if !has_link.as_bool() {
        return None;
      }
      let link: Option<Retained<AnyObject>> =
        msg_send![view, displayLinkWithTarget: &*target, selector: sel!(lurqRefreshed:)];
      let link = link?;
      let run_loop: Retained<AnyObject> = msg_send![objc2::class!(NSRunLoop), mainRunLoop];
      // The common modes: a live resize and an open menu run the loop in modes of their own.
      let _: () = msg_send![&*link, addToRunLoop: &*run_loop, forMode: NSRunLoopCommonModes];
      Some(Self { link, target })
    }
  }

  /// Listens for the refreshes to come.
  fn listen(&self) {
    self.target.ivars().idle.set(0);
    // SAFETY: on the main thread.
    let _: () = unsafe { msg_send![&*self.link, setPaused: false] };
  }
}

impl Drop for DisplayLink {
  fn drop(&mut self) {
    // The run loop holds the link, and the link its target.
    // SAFETY: on the main thread.
    let _: () = unsafe { msg_send![&*self.link, invalidate] };
  }
}

/// What a window's view gives its engine on the render thread, made as the window's first frame is handed over. Main
/// thread only.
pub(super) struct View {
  #[cfg(feature = "wgpu")]
  layer: Option<WindowLayer>,
  link: Option<DisplayLink>,
}

impl View {
  pub(super) fn new(handle: WindowHandle<'_>, window: &Arc<Window>, main: MainThreadMarker) -> Self {
    let link = DisplayLink::new(handle, window, main);
    window.lock().paced = link.is_some();
    Self {
      #[cfg(feature = "wgpu")]
      layer: WindowLayer::of(handle, main),
      link,
    }
  }

  #[cfg(feature = "wgpu")]
  pub(super) fn layer(&self) -> Option<WindowLayer> {
    self.layer.clone()
  }

  /// A frame is handed over: the refresh that takes it is listened for.
  pub(super) fn frame_handed_over(&self) {
    if let Some(link) = &self.link {
      link.listen();
    }
  }

  /// The engine draws to the view no more.
  pub(super) fn remove(self, main: MainThreadMarker) {
    #[cfg(feature = "wgpu")]
    if let Some(layer) = self.layer {
      layer.remove(main);
    }
    #[cfg(not(feature = "wgpu"))]
    let _ = main;
  }
}

/// Gives this thread the main thread's standing with the scheduler: the UI thread waits for it (a frame of a new
/// size), and so does the display. A thread is made with less, and is the first to be given a slower core.
pub(super) fn work_as_the_ui_does() {
  const USER_INTERACTIVE: u32 = 0x21;
  unsafe extern "C" {
    fn pthread_set_qos_class_self_np(class: u32, relative_priority: std::ffi::c_int) -> std::ffi::c_int;
  }
  // SAFETY: of this thread alone. Refused, the thread draws as it was made.
  let _ = unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
}
