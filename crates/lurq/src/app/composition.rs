//! A transparent window's frames on Windows, given to the compositor through DirectComposition.
//!
//! A swap chain made for a window's `HWND` is opaque: DXGI takes no alpha from it, and what the app leaves
//! undrawn comes out in the clear colour. A swap chain made for composition takes premultiplied alpha, and is
//! shown as the content of a visual the window's composition target holds, over the window's own surface. The
//! shell makes a transparent window as winit does (its own surface blended by its alpha, which nothing draws
//! into), so that what is under the window shows where the visual leaves it clear; a renderer that draws to the
//! window's own surface still shows. The renderers (`wgpu` under Direct3D 12, and `dx12`) present into the
//! visual.

use windows::{
  Win32::{
    Foundation::HWND,
    Graphics::DirectComposition::{
      DCompositionCreateDevice2, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
    },
  },
  core::{IUnknown, Interface, Param, Result},
};

/// The composition of a window's frames: the window's target, and the visual its swap chain is shown in. Kept as
/// long as the swap chain is: the window shows nothing once it goes.
pub(crate) struct WindowComposition {
  device: IDCompositionDevice,
  // The target holds the visual on the window; it is not used after it is made.
  _target: IDCompositionTarget,
  visual: IDCompositionVisual,
}

// SAFETY: a renderer makes its window's composition with its surface, on the thread that draws, and uses and drops
// it there: an engine goes to lurq's render thread when it is made, before it has a surface, and is not moved again.
// DirectComposition's objects take calls from any thread of the process, one at a time.
unsafe impl Send for WindowComposition {}

impl WindowComposition {
  /// The composition of `hwnd`'s frames, with no content yet.
  pub(crate) fn new(hwnd: HWND) -> Result<Self> {
    // Safety: the calls take a window the caller has and objects made here.
    unsafe {
      // Made without a device that draws: the content is a swap chain, which needs none.
      let device: IDCompositionDevice = DCompositionCreateDevice2(None::<&IUnknown>)?;
      // Under the window's child windows, as a window's own surface is: a native control the app puts in the
      // window shows over what lurq draws.
      let target = device.CreateTargetForHwnd(hwnd, false)?;
      let visual = device.CreateVisual()?;
      target.SetRoot(&visual)?;
      device.Commit()?;
      Ok(Self {
        device,
        _target: target,
        visual,
      })
    }
  }

  /// Shows `swap_chain` in the window.
  #[cfg_attr(not(feature = "dx12"), allow(dead_code))]
  pub(crate) fn show(&self, swap_chain: impl Param<IUnknown>) -> Result<()> {
    // Safety: the visual and the device are this one's.
    unsafe {
      self.visual.SetContent(swap_chain)?;
      self.device.Commit()
    }
  }

  /// Tells the compositor what was set on the visual since it was last told: a renderer that sets the content
  /// itself commits after it does.
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn commit(&self) -> Result<()> {
    // Safety: the device is this one's.
    unsafe { self.device.Commit() }
  }

  /// The raw `IDCompositionVisual` the swap chain is shown in, for a renderer that sets it as its content itself:
  /// wgpu's `SurfaceTargetUnsafe::CompositionVisual`.
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn visual_raw(&self) -> *mut std::ffi::c_void {
    self.visual.as_raw()
  }
}
