//! A window's Metal layer on macOS, made on the main thread for an engine that draws on another.
//!
//! A surface is made of a window's view, and AppKit lets a view be asked for its layer on the main thread alone. The
//! layer itself may be drawn to from any thread. So where a window's engine is on lurq's render thread
//! (`app::render_thread`), the layer is made here, on the main thread, as the window's first frame is handed over,
//! and the engine makes its surface of the layer.
use std::ffi::c_void;

use objc2::{Encode, Encoding, MainThreadMarker, class, msg_send, rc::Retained, runtime::AnyObject};
use raw_window_handle::{RawWindowHandle, WindowHandle};

/// A window's `CAMetalLayer`, which follows the size and the scale of the window's view. It may be drawn to from any
/// thread: see [`RenderEngine::set_window_layer`](super::render_engine::RenderEngine::set_window_layer).
#[derive(Clone)]
pub struct WindowLayer {
  layer: Retained<AnyObject>,
  /// The layer was made for lurq and put into the view's, and is not the view's own.
  made: bool,
}

// SAFETY: Core Animation's layers are retained and released from any thread, and a `CAMetalLayer` gives its drawables
// and takes its settings on any. What is of the view's (making the layer, taking it out of the view) is done where a
// `MainThreadMarker` is given.
unsafe impl Send for WindowLayer {}
// SAFETY: as above; the layer's properties are read and set atomically.
unsafe impl Sync for WindowLayer {}

impl WindowLayer {
  /// The layer of the view `window` is the handle of: the view's own where that is a Metal layer, else one made in
  /// it. None for a window of another kind than AppKit's.
  pub(crate) fn of(window: WindowHandle<'_>, _main: MainThreadMarker) -> Option<Self> {
    let RawWindowHandle::AppKit(handle) = window.as_raw() else {
      return None;
    };
    // SAFETY: on the main thread, and the view is alive while its handle is borrowed.
    let layer = unsafe { raw_window_metal::Layer::from_ns_view(handle.ns_view) };
    let made = !layer.pre_existing();
    // SAFETY: `into_raw` gives a live object and the count it held.
    let layer = unsafe { Retained::from_raw(layer.into_raw().as_ptr().cast::<AnyObject>()) }?;
    Some(Self { layer, made })
  }

  /// The layer, for what it is asked here.
  pub(crate) fn object(&self) -> &AnyObject {
    &self.layer
  }

  /// The `CAMetalLayer`, alive for as long as this is: what a surface is made of
  /// (`wgpu::SurfaceTargetUnsafe::CoreAnimationLayer`).
  pub fn as_ptr(&self) -> *mut c_void {
    Retained::as_ptr(&self.layer).cast_mut().cast()
  }

  /// Takes the layer out of the view, once nothing draws to it: another engine's layer takes its place, and this
  /// one's last frame would stay under it, where a transparent window shows it.
  pub(crate) fn remove(self, _main: MainThreadMarker) {
    if self.made {
      // SAFETY: on the main thread.
      let _: () = unsafe { msg_send![&*self.layer, removeFromSuperlayer] };
    }
  }
}

/// Gives the window server what this thread changed of its layers.
///
/// Core Animation gathers a thread's changes and commits them as the thread's run loop turns; the render thread has
/// none, and its changes (whether the layer is opaque) would never be seen. The main thread commits its own, with
/// the frame's other changes.
pub(crate) fn commit_layer_changes() {
  if MainThreadMarker::new().is_none() {
    // SAFETY: takes nothing, and may be told on any thread.
    let _: () = unsafe { msg_send![class!(CATransaction), flush] };
  }
}

/// How a frame of a window reaches the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
  /// By itself, as soon as it is drawn.
  Apart,
  /// In the main thread's transaction, which gives the window the size the frame is of.
  WithTheWindow,
  /// Not now: the transaction has a frame of the window already. A second one in it is not shown when the
  /// transaction ends, and the first, of a size the window no longer has, would stay.
  Later,
}

/// Tells how a window's frames are shown while its size changes.
///
/// A window's new size reaches the display as the main thread's transaction it was given in ends, at the end of the
/// loop's turn. A frame presented by itself gets there before or after it, and the layer stretches what it has to the
/// size it is given: the window is seen stretched for a refresh or two at each step of a resize. A frame presented in
/// that transaction (`CAMetalLayer.presentsWithTransaction`) is shown with the size.
///
/// The transaction has not ended while the size the layer has is not the one it has on the display. It is not asked
/// itself: AppKit resizes a window in transactions of its own inside it, and what one of them holds goes with it.
#[derive(Default)]
pub(crate) struct WindowTransaction {
  /// The size on the display as the last frame was presented in a transaction: while that is still there, the
  /// transaction has not ended.
  presented_over: Option<Size>,
}

impl WindowTransaction {
  /// How a frame drawn now is shown on `layer`. `resized`: it is the first of its size. Anywhere but on the main
  /// thread a frame is shown by itself.
  pub(crate) fn shown(&mut self, layer: &AnyObject, resized: bool) -> Shown {
    if MainThreadMarker::new().is_none() {
      return Shown::Apart;
    }
    match on_display(layer) {
      Some(size) if size != size_of(layer) => {
        if self.presented_over == Some(size) {
          Shown::Later
        } else if resized {
          Shown::WithTheWindow
        } else {
          Shown::Apart
        }
      }
      _ => {
        self.presented_over = None;
        Shown::Apart
      }
    }
  }

  /// A frame was presented to `layer` in the transaction there is now.
  pub(crate) fn presented(&mut self, layer: &AnyObject) {
    self.presented_over = on_display(layer);
  }
}

/// `CGRect` and what is in it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
  origin: Point,
  size: Size,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
  x: f64,
  y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Size {
  width: f64,
  height: f64,
}

// SAFETY: the system's structures, field for field.
unsafe impl Encode for Point {
  const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: as above.
unsafe impl Encode for Size {
  const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: as above.
unsafe impl Encode for Rect {
  const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
}

/// The size the layer has, on the display or not yet.
fn size_of(layer: &AnyObject) -> Size {
  // SAFETY: a `CALayer`, whose bounds are read on any thread.
  let bounds: Rect = unsafe { msg_send![layer, bounds] };
  bounds.size
}

/// The size the layer has on the display; none before it was there.
fn on_display(layer: &AnyObject) -> Option<Size> {
  // SAFETY: a `CALayer`, which gives a copy of itself as it is on the display.
  let shown: Option<Retained<AnyObject>> = unsafe { msg_send![layer, presentationLayer] };
  shown.map(|shown| size_of(&shown))
}
