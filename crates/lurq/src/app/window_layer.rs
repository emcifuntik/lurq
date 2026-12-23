//! A window's Metal layer on macOS, made on the main thread for an engine that draws on another.
//!
//! A surface is made of a window's view, and AppKit lets a view be asked for its layer on the main thread alone. The
//! layer itself may be drawn to from any thread. So where a window's engine is on lurq's render thread
//! (`app::render_thread`), the layer is made here, on the main thread, as the window's first frame is handed over,
//! and the engine makes its surface of the layer.
use std::ffi::c_void;

use objc2::{MainThreadMarker, msg_send, rc::Retained, runtime::AnyObject};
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
    let _: () = unsafe { msg_send![objc2::class!(CATransaction), flush] };
  }
}
