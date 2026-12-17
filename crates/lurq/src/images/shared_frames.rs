//! Frames another renderer draws, in textures lurq makes and shares by their handles.
//!
//! An engine built on another version of wgpu, or on Direct3D or Vulkan with no wgpu at all, has no type in common
//! with lurq's renderer: a texture of its device is nothing to lurq's. What two devices of one card do share is a
//! texture the system shares by a handle. So lurq makes a few such textures, of the size the box that shows them
//! has in physical pixels, and gives them out one at a time ([`SharedFrames::acquire`]); the renderer opens each
//! by its handle in its own API, draws into it and shows it ([`SharedFrame::present`]). lurq draws it as it draws
//! the frames of a video that stay on the card ([`CardFrames`]): from where it is, under the `wgpu` renderer on
//! Direct3D 12 and on Vulkan and under lurq's own `dx12` one, and nothing of it is copied.
//!
//! A texture is given out again once lurq's card has done the work that drew the frame in it, and while it is out
//! no other frame is drawn into it. When the box changes size, the next texture given out is of a new set of the
//! new size; the frame shown before stays until one of the new set is shown and written, so that a resize leaves
//! no frame with nothing in the box.

use std::sync::{
  Arc,
  atomic::{AtomicBool, AtomicU64, Ordering},
};

use parking_lot::Mutex;
use windows::{
  Win32::{
    Foundation::{CloseHandle, HANDLE, HMODULE, LUID},
    Graphics::{
      Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1},
      Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        D3D11_FENCE_FLAG_SHARED, D3D11_RESOURCE_MISC_SHARED, D3D11_RESOURCE_MISC_SHARED_NTHANDLE, D3D11_SDK_VERSION,
        D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11CreateDevice, ID3D11Device, ID3D11Device5, ID3D11Fence,
        ID3D11Texture2D,
      },
      Dxgi::{
        Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
        CreateDXGIFactory1, DXGI_SHARED_RESOURCE_READ, DXGI_SHARED_RESOURCE_WRITE, IDXGIAdapter, IDXGIFactory4,
        IDXGIResource1,
      },
    },
  },
  core::{Interface, PCWSTR},
};

use super::{
  CardCrop, CardFrame, CardFrames, CardSurface, FrameWakers, ImageData, ImagePixelFormat, NativeImageBackend,
  NativeImageData, card_frames_adapter,
};

/// How many textures a set has by default: one shown, one the renderer draws into, and one lurq's card may still
/// be reading.
const TEXTURES: usize = 3;
/// The largest side of a texture: Direct3D 11's.
const LARGEST: u32 = 16384;
/// What a fence's handle may do: everything, as `ID3D11Fence::CreateSharedHandle` asks.
const GENERIC_ALL: u32 = 0x1000_0000;

/// Frames another renderer draws, in textures lurq makes on the card it draws on and shares by their handles, of the
/// size of the box that shows them: what an engine of another version of wgpu, or of Direct3D or Vulkan, draws
/// into lurq with. Shown by [`GpuViewport::shared`](crate::components::GpuViewport::shared).
///
/// The renderer, on a thread of its own or in lurq's frames, takes a texture nothing draws
/// ([`acquire`](Self::acquire)), opens it by its [handle](SharedFrame::handle) on its device the first time it is
/// given it, draws into it, and shows it ([`present`](SharedFrame::present) once its card has done the drawing, or
/// [`present_at`](SharedFrame::present_at) with the value its queue signals on the frames'
/// [fence](SharedFrame::fence)). The textures are `B8G8R8A8_UNORM`, and hold color encoded as a picture's (sRGB),
/// as the bytes of a screen are: a shader that writes linear color encodes it.
///
/// Its clones are the same frames. On Windows, with the `wgpu` or the `dx12` renderer. The guide is
/// `docs/src/content/docs/gpu-viewport.md`.
#[derive(Clone)]
pub struct SharedFrames {
  state: Arc<SharedFramesState>,
  native: NativeImageData,
}

/// What the frames and the picture of them share: what the UI and the renderers see of them.
pub(crate) struct SharedFramesState {
  /// How many textures a set has.
  textures: usize,
  /// The size of the box that shows the frames, in physical pixels, as the window that drew it last saw it.
  wanted: Mutex<Option<(u32, u32)>>,
  /// The set of textures given out now, and the device that made it.
  made: Mutex<Option<Made>>,
  /// The set whose frames are drawn: the one given out, or the one before it until a frame of the new one is shown
  /// and written.
  shown: Mutex<Option<CardFrames>>,
  /// A new set whose newest frame is shown and not written yet: it takes the place of `shown` once it is.
  pending: Mutex<Option<CardFrames>>,
  /// The fence and the value the newest frame shown waits for, where it was shown with one and is not known to be
  /// written.
  awaited: Mutex<Option<(SharedFence, u64)>>,
  /// How many frames were shown.
  count: AtomicU64,
  wakers: FrameWakers,
}

/// A device of Direct3D 11 on the card lurq draws on, its fence, and the set of textures it made last.
struct Made {
  /// The card, by its identifier.
  adapter: (u32, i32),
  device: ID3D11Device,
  fence: ID3D11Fence,
  /// The fence's handle that is given out, closed with this.
  fence_handle: isize,
  set: Option<Set>,
  /// How many sets were made, the number of the next one.
  sets: u64,
}

// SAFETY: a device of Direct3D 11 is free-threaded, and its fence and textures are only made and shared here, under
// the lock that holds them; nothing draws with them.
unsafe impl Send for Made {}

/// The frames' fence, which lurq reads how far it is of, from any thread.
#[derive(Clone)]
struct SharedFence(ID3D11Fence);

// SAFETY: `ID3D11Fence::GetCompletedValue` may be called from any thread; nothing else is called on it.
unsafe impl Send for SharedFence {}
// SAFETY: as above.
unsafe impl Sync for SharedFence {}

impl SharedFence {
  /// The value the fence has reached.
  fn reached(&self) -> u64 {
    // SAFETY: the fence is read.
    unsafe { self.0.GetCompletedValue() }
  }
}

impl Drop for Made {
  fn drop(&mut self) {
    // SAFETY: the handle is this one's own, made by `CreateSharedHandle`.
    unsafe {
      let _ = CloseHandle(HANDLE(self.fence_handle as _));
    }
  }
}

/// A set of textures of one size: the frames of the card lurq draws them as, and which of them are not given out.
struct Set {
  number: u64,
  size: (u32, u32),
  frames: CardFrames,
  /// Kept so that the textures live as long as the set; the frames hold their handles.
  _textures: Vec<ID3D11Texture2D>,
  free: Arc<[AtomicBool]>,
}

impl Default for SharedFrames {
  fn default() -> Self {
    Self::new()
  }
}

impl SharedFrames {
  /// Frames of three textures, none made yet: they are made of the box's size once a window has drawn the box.
  pub fn new() -> Self {
    Self::with_textures(TEXTURES)
  }

  /// Frames of `textures` textures, two at least and eight at most: more let the renderer draw ahead of lurq's
  /// card, at the cost of the memory of one frame each.
  pub fn with_textures(textures: usize) -> Self {
    let state = Arc::new(SharedFramesState {
      textures: textures.clamp(2, 8),
      wanted: Mutex::new(None),
      made: Mutex::new(None),
      shown: Mutex::new(None),
      pending: Mutex::new(None),
      awaited: Mutex::new(None),
      count: AtomicU64::new(0),
      wakers: FrameWakers::default(),
    });
    // The picture's own size says nothing: a frame says which part of its texture it is, and the box is sized by
    // the layout.
    let native = NativeImageData::new_with_continuous_redraw(
      1,
      1,
      ImagePixelFormat::Rgba8,
      NativeImageBackend::CardFrames,
      Arc::clone(&state),
      true,
    )
    .shapeless();
    Self { state, native }
  }

  /// The frames as a picture of the layout, what a [`GpuViewport`](crate::components::GpuViewport) is made of.
  pub fn image_data(&self) -> ImageData {
    self.native.image_data()
  }

  /// The size of the box that shows the frames, in physical pixels: the size of the textures
  /// [`acquire`](Self::acquire) gives out. `None` before a window has drawn the box. Where several boxes show the
  /// frames, the one drawn last.
  pub fn size(&self) -> Option<(u32, u32)> {
    *self.state.wanted.lock()
  }

  /// The card the textures are made on, by the two halves of its identifier (its LUID): the renderer draws on a
  /// device of this card, for a device of another opens nothing of them. `None` where no renderer of lurq's that
  /// draws such frames has started.
  pub fn adapter(&self) -> Option<(u32, i32)> {
    card_frames_adapter()
  }

  /// A texture of the box's size that nothing draws into now, for the renderer to draw the next frame into. Its
  /// textures are made the first time, and again when the box has another size or lurq draws on another card.
  /// `None` before a window has drawn the box, where lurq draws on no card that opens such textures (another
  /// renderer, a machine with no card of Direct3D 11), where the card makes none, and where each texture is out
  /// or still read by lurq's card: the renderer skips the frame, or tries again at its next one.
  pub fn acquire(&self) -> Option<SharedFrame> {
    let size = (*self.state.wanted.lock())?;
    let adapter = card_frames_adapter()?;
    let mut made = self.state.made.lock();
    if made.as_ref().is_none_or(|made| made.adapter != adapter) {
      // SAFETY: a device of the card's is made, and a fence of it.
      *made = Some(unsafe { Made::on(adapter) }.ok()?);
    }
    let made = made.as_mut()?;
    if made.set.as_ref().is_none_or(|set| set.size != size) {
      made.sets += 1;
      // SAFETY: the textures are made with the device, and their handles given to the frames to keep.
      made.set = Some(unsafe { made.set_of(made.sets, size, self.state.textures) }.ok()?);
    }
    let set = made.set.as_ref()?;
    let index = (0..set.free.len()).find(|index| set.free[*index].swap(false, Ordering::AcqRel))?;
    Some(SharedFrame {
      state: Arc::clone(&self.state),
      frames: set.frames.clone(),
      set: set.number,
      index,
      size: set.size,
      handle: set.frames.surfaces()[index].handles().0,
      fence: made.fence_handle,
      fence_object: SharedFence(made.fence.clone()),
      adapter,
      free: Some(Free {
        free: Arc::clone(&set.free),
        index,
      }),
    })
  }
}

impl Made {
  /// A device of Direct3D 11 on the card `adapter`, and a fence of it shared by a handle.
  unsafe fn on(adapter: (u32, i32)) -> windows::core::Result<Self> {
    unsafe {
      let cards: IDXGIFactory4 = CreateDXGIFactory1()?;
      let card: IDXGIAdapter = cards.EnumAdapterByLuid(LUID {
        LowPart: adapter.0,
        HighPart: adapter.1,
      })?;
      let mut device: Option<ID3D11Device> = None;
      D3D11CreateDevice(
        Some(&card),
        D3D_DRIVER_TYPE_UNKNOWN,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        None,
      )?;
      let device = device.ok_or_else(windows::core::Error::empty)?;
      let mut fence: Option<ID3D11Fence> = None;
      device
        .cast::<ID3D11Device5>()?
        .CreateFence(0, D3D11_FENCE_FLAG_SHARED, &mut fence)?;
      let fence = fence.ok_or_else(windows::core::Error::empty)?;
      let fence_handle = fence.CreateSharedHandle(None, GENERIC_ALL, PCWSTR::null())?.0 as isize;
      Ok(Self {
        adapter,
        device,
        fence,
        fence_handle,
        set: None,
        sets: 0,
      })
    }
  }

  /// A set of `count` textures `size` large, numbered `number`, each shared by a handle the renderer may write
  /// with, and their frames with a handle of the fence of their own.
  unsafe fn set_of(&self, number: u64, size: (u32, u32), count: usize) -> windows::core::Result<Set> {
    unsafe {
      let like = D3D11_TEXTURE2D_DESC {
        Width: size.0,
        Height: size.1,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: (D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0 | D3D11_RESOURCE_MISC_SHARED.0) as u32,
      };
      let (mut textures, mut surfaces) = (Vec::with_capacity(count), Vec::with_capacity(count));
      let close = |surfaces: &[CardSurface]| {
        for surface in surfaces {
          let _ = CloseHandle(HANDLE(surface.handles().0 as _));
        }
      };
      for _ in 0..count {
        let mut made = None;
        let shared = self
          .device
          .CreateTexture2D(&like, None, Some(&mut made))
          .and_then(|()| made.ok_or_else(windows::core::Error::empty))
          .and_then(|made| {
            let handle = made.cast::<IDXGIResource1>()?.CreateSharedHandle(
              None,
              DXGI_SHARED_RESOURCE_READ.0 | DXGI_SHARED_RESOURCE_WRITE.0,
              PCWSTR::null(),
            )?;
            Ok((made, handle))
          });
        match shared {
          Ok((made, handle)) => {
            textures.push(made);
            surfaces.push(CardSurface::Rgba(handle.0 as isize));
          }
          Err(error) => {
            close(&surfaces);
            return Err(error);
          }
        }
      }
      // The frames close the handles they are given: the fence's is shared again for them.
      let fence = match self.fence.CreateSharedHandle(None, GENERIC_ALL, PCWSTR::null()) {
        Ok(fence) => fence.0 as isize,
        Err(error) => {
          close(&surfaces);
          return Err(error);
        }
      };
      // SAFETY: the handles are of textures of one kind and size, and of a fence, made to be shared, given away.
      let frames = CardFrames::with_fence(surfaces, fence);
      Ok(Set {
        number,
        size,
        frames,
        _textures: textures,
        free: (0..count).map(|_| AtomicBool::new(true)).collect(),
      })
    }
  }
}

impl SharedFramesState {
  /// A window drew the box that shows the frames `width` by `height` physical pixels large.
  pub(crate) fn drawn_in(&self, width: f32, height: f32) {
    let side = |length: f32| (length.ceil() as u32).clamp(1, LARGEST);
    *self.wanted.lock() = Some((side(width), side(height)));
  }

  /// The set whose frames are drawn, where a frame was shown. A new set takes the place of the one before once its
  /// newest frame is written: a renderer that opened it before would have nothing of it to draw yet.
  pub(crate) fn card_frames(&self) -> Option<CardFrames> {
    if !self.waits() {
      let pending = self.pending.lock().take();
      if let Some(pending) = pending {
        *self.shown.lock() = Some(pending);
      }
    }
    self.shown.lock().clone()
  }

  /// Whether the newest frame shown waits for its fence: the window looks again at every refresh until it is
  /// written, as nothing tells it when.
  pub(crate) fn waits(&self) -> bool {
    let mut awaited = self.awaited.lock();
    let waits = awaited.as_ref().is_some_and(|(fence, value)| fence.reached() < *value);
    if !waits {
      *awaited = None;
    }
    waits
  }

  /// How many frames were shown: the version of the picture of the frames.
  pub(crate) fn count(&self) -> u64 {
    self.count.load(Ordering::Acquire)
  }

  pub(crate) fn wakers(&self) -> &FrameWakers {
    &self.wakers
  }
}

/// Gives a texture back to its set when lurq has finished with its frame, or when a frame given out is never
/// shown.
struct Free {
  free: Arc<[AtomicBool]>,
  index: usize,
}

impl Drop for Free {
  fn drop(&mut self) {
    self.free[self.index].store(true, Ordering::Release);
  }
}

/// A texture of [`SharedFrames`] given out for the renderer to draw a frame into. Shown with
/// [`present`](Self::present) or [`present_at`](Self::present_at); dropped unshown, it is given out again.
pub struct SharedFrame {
  state: Arc<SharedFramesState>,
  frames: CardFrames,
  set: u64,
  index: usize,
  size: (u32, u32),
  handle: isize,
  fence: isize,
  fence_object: SharedFence,
  adapter: (u32, i32),
  free: Option<Free>,
}

impl SharedFrame {
  /// The size of the texture in pixels: the box's, in physical pixels, when it was given out.
  pub fn size(&self) -> (u32, u32) {
    self.size
  }

  /// Which set of textures this one is of. The textures of a set are given out again and again, and the
  /// renderer opens each once: a set of another number is of new textures, and those of the set before are
  /// let go of.
  pub fn set(&self) -> u64 {
    self.set
  }

  /// Which texture of its set this is, counted from 0.
  pub fn index(&self) -> usize {
    self.index
  }

  /// The NT handle the texture is shared by: a `B8G8R8A8_UNORM` texture of Direct3D 11 that may be drawn into
  /// (`D3D11_BIND_RENDER_TARGET`) and sampled. Opened by Direct3D 12 with `ID3D12Device::OpenSharedHandle` as an
  /// `ID3D12Resource`, by Direct3D 11 with `ID3D11Device1::OpenSharedResource1`, by Vulkan as memory of the kind
  /// `VK_EXTERNAL_MEMORY_HANDLE_TYPE_D3D11_TEXTURE_BIT` (`VK_KHR_external_memory_win32`), and so by wgpu of any
  /// version through its hal. The handle is lurq's: the renderer does not close it, and it holds as long as the
  /// set does, which is until a texture of another set is given out and no frame of this one is shown.
  pub fn handle(&self) -> isize {
    self.handle
  }

  /// The NT handle of the frames' fence, a fence of Direct3D 11 shared (`D3D11_FENCE_FLAG_SHARED`): opened by
  /// Direct3D 12 as an `ID3D12Fence`, by Direct3D 11 with `ID3D11Device5::OpenSharedFence`, and by Vulkan as a
  /// timeline semaphore of the kind `VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_D3D12_FENCE_BIT`. It is one fence for all
  /// the frames, whose values the renderer chooses, each larger than the one before; lurq's. See
  /// [`present_at`](Self::present_at).
  pub fn fence(&self) -> isize {
    self.fence
  }

  /// The card the texture is on, by the two halves of its identifier (its LUID): the renderer's device is of
  /// this card.
  pub fn adapter(&self) -> (u32, i32) {
    self.adapter
  }

  /// Shows the frame, all of it written: the renderer's card has done its drawing (a wait on its queue, or a
  /// call back of it when its work is done). It is drawn from the next frame of each window that shows it.
  pub fn present(self) {
    self.shown(None);
  }

  /// Shows the frame once the frames' [fence](Self::fence) reaches `value`, which the renderer's queue signals
  /// after the work that draws it (`ID3D12CommandQueue::Signal`, `ID3D11DeviceContext4::Signal`, a signal of the
  /// timeline semaphore): nothing waits for it, and the frame before is drawn until then.
  pub fn present_at(self, value: u64) {
    self.shown(Some(value));
  }

  fn shown(mut self, ready: Option<u64>) {
    let (width, height) = self.size;
    let mut frame = CardFrame::of(self.index).crop(CardCrop {
      left: 0,
      top: 0,
      width,
      height,
    });
    if let Some(value) = ready {
      frame = frame.ready_at(value);
    }
    if let Some(free) = self.free.take() {
      frame = frame.lease(free);
    }
    self.frames.show(frame);
    *self.state.awaited.lock() = ready.map(|value| (self.fence_object.clone(), value));
    // A frame of a new set takes the place of the set drawn before once it is written: at once where it is, and
    // where it waits for the fence, when the renderer next asks after it is signalled.
    {
      let mut shown = self.state.shown.lock();
      let mut pending = self.state.pending.lock();
      if shown.as_ref().is_some_and(|shown| shown.same(&self.frames)) {
        *pending = None;
      } else if ready.is_some() {
        *pending = Some(self.frames.clone());
      } else {
        *shown = Some(self.frames.clone());
        *pending = None;
      }
    }
    self.state.count.fetch_add(1, Ordering::AcqRel);
    self.state.wakers.wake();
  }
}
