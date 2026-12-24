//! The frames of a video that stay on the graphics card, on Android: the buffers of the system's (`AHardwareBuffer`)
//! its decoder writes them in.
//!
//! What decodes a video renders into the surface of an `ImageReader`, and each picture that comes out of the reader
//! is such a buffer. It says which of them holds the frame to show ([`HardwareBufferFrames::show`]); the `wgpu`
//! renderer reads the buffer with the graphics card, under Vulkan. A frame is never in the memory of the program.
//!
//! A frame says more than which buffer it is in: the part of the buffer that is the picture
//! ([`HardwareBufferFrame::crop`]), how its gray and color are made red, green and blue
//! ([`HardwareBufferFrame::colors`]), and something to be let go of once the card has finished reading the buffer
//! ([`HardwareBufferFrame::lease`]), which is how a decoder knows that the buffer is its own again.
//!
//! **A frame that is shown is written.** No fence is taken: what draws reads the buffer at once. A decoder whose
//! image comes with a fence (`AImageReader_acquireNextImageAsync`) waits for it before it shows the frame; one that
//! acquires the image without asking for the fence (`AImageReader_acquireNextImage`) is given it written.

use std::{
  any::Any,
  ffi::c_void,
  ptr::NonNull,
  sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
  },
};

use parking_lot::Mutex;

use super::{CardCrop, CardFramesWay, CardLease, FrameWakers, YuvColors, card_frame_parts::FoundWay};

/// What the system says of a buffer (`AHardwareBuffer_Desc`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Description {
  width: u32,
  height: u32,
  layers: u32,
  format: u32,
  usage: u64,
  stride: u32,
  reserved: u32,
  reserved_too: u64,
}

// The system's, since Android 8 (level 26).
#[link(name = "nativewindow")]
unsafe extern "C" {
  fn AHardwareBuffer_acquire(buffer: *mut c_void);
  fn AHardwareBuffer_release(buffer: *mut c_void);
  fn AHardwareBuffer_describe(buffer: *const c_void, description: *mut Description);
}

/// A buffer of the system's (`AHardwareBuffer`), held: it is there for as long as this and its clones are.
///
/// Holding it keeps its memory and says nothing of what is in it: a decoder writes its next frame into a buffer that
/// is given back to it, held or not. [`HardwareBufferFrame::lease`] is what tells the decoder when it may.
#[derive(Debug, PartialEq, Eq)]
pub struct HardwareBuffer {
  buffer: NonNull<c_void>,
}

// SAFETY: the system counts who holds a buffer atomically, and lets any thread hold, describe and let go of it.
unsafe impl Send for HardwareBuffer {}
// SAFETY: as above; nothing of the buffer is changed through a shared reference.
unsafe impl Sync for HardwareBuffer {}

impl HardwareBuffer {
  /// Holds `buffer`, and lets go of it when this is dropped.
  ///
  /// # Safety
  ///
  /// `buffer` is an `AHardwareBuffer*` that is held for as long as this call takes: that of an `AImage` which is not
  /// closed yet, or one of `AHardwareBuffer_allocate`'s.
  ///
  /// # Panics
  ///
  /// Where `buffer` is null.
  pub unsafe fn retain(buffer: *mut c_void) -> Self {
    let buffer = NonNull::new(buffer).expect("a buffer of the system's is not null");
    // SAFETY: the caller holds the buffer.
    unsafe { AHardwareBuffer_acquire(buffer.as_ptr()) };
    Self { buffer }
  }

  /// The `AHardwareBuffer*`, there for as long as this is.
  pub fn as_ptr(&self) -> *mut c_void {
    self.buffer.as_ptr()
  }

  /// The size of the buffer in pixels, which may be larger than the picture in it.
  pub fn size(&self) -> (u32, u32) {
    let said = self.described();
    (said.width, said.height)
  }

  /// The system's number of the buffer's format.
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn format(&self) -> u32 {
    self.described().format
  }

  /// What the buffer may be used for (`AHardwareBuffer_UsageFlags`).
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn usage(&self) -> u64 {
    self.described().usage
  }

  /// How many pictures of its size the buffer has.
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn layers(&self) -> u32 {
    self.described().layers
  }

  fn described(&self) -> Description {
    let mut description = Description::default();
    // SAFETY: the buffer is held by this, and the description is one the system writes whole.
    unsafe { AHardwareBuffer_describe(self.as_ptr(), &mut description) };
    description
  }
}

impl Clone for HardwareBuffer {
  fn clone(&self) -> Self {
    // SAFETY: the buffer is held by this.
    unsafe { Self::retain(self.as_ptr()) }
  }
}

impl Drop for HardwareBuffer {
  fn drop(&mut self) {
    // SAFETY: the buffer was held when this was made, and is let go of once.
    unsafe { AHardwareBuffer_release(self.as_ptr()) };
  }
}

/// A frame to show: the buffer it is in, all of it written, and what else is known of it.
#[derive(Clone)]
pub struct HardwareBufferFrame {
  pub(crate) buffer: HardwareBuffer,
  pub(crate) crop: Option<CardCrop>,
  pub(crate) lease: Option<CardLease>,
  pub(crate) colors: YuvColors,
}

impl HardwareBufferFrame {
  /// The frame in `buffer`, which is written.
  pub fn of(buffer: HardwareBuffer) -> Self {
    Self {
      buffer,
      crop: None,
      lease: None,
      colors: YuvColors::BT709,
    }
  }

  /// The part of the buffer that is the picture (`AImage_getCropRect`). Without it the picture is the part at the
  /// buffer's top left corner that is as large as the image.
  pub fn crop(mut self, crop: CardCrop) -> Self {
    self.crop = Some(crop);
    self
  }

  /// Something that is dropped once the card has finished with this frame: when another frame has taken its place
  /// and everything that read the buffer is done, or at once where it was never read. A decoder puts here what
  /// gives the buffer back to it, an `AImage` or what holds one.
  pub fn lease(mut self, lease: impl Any + Send + Sync) -> Self {
    self.lease = Some(Arc::new(lease));
    self
  }

  /// How the frame's gray and color are red, green and blue. Without it a frame is BT.709 of the video range.
  /// What the driver suggests for the buffer is not asked: it was seen to say BT.601 of the full range for a
  /// stream of neither.
  pub fn colors(mut self, colors: YuvColors) -> Self {
    self.colors = colors;
    self
  }
}

/// The frames of a video that stay on the graphics card, on Android: the buffer that holds the frame to show, one
/// after another ([`show`](Self::show)). The `wgpu` renderer draws them under Vulkan where the driver has what it
/// takes, which [`hardware_buffer_frames_drawn`] says; where it has not, what decodes gives its frames in an image
/// of memory.
///
/// Made into an image with
/// [`NativeImageData::from_hardware_buffer_frames`](super::NativeImageData::from_hardware_buffer_frames), which is
/// drawn again by itself with each frame shown.
///
/// A decoder has a handful of buffers and writes them again and again. The renderer opens each once, which takes
/// milliseconds, and keeps it: frames that come in a new buffer each time are drawn, slowly.
#[derive(Clone, Default)]
pub struct HardwareBufferFrames {
  state: Arc<State>,
}

#[derive(Default)]
struct State {
  /// The frame to show, and how many were shown with it.
  shown: Mutex<Option<(u64, HardwareBufferFrame)>>,
  count: AtomicU64,
  wakers: FrameWakers,
  way: FoundWay,
}

impl HardwareBufferFrames {
  /// Frames of which none is shown yet.
  pub fn new() -> Self {
    Self::default()
  }

  /// Says `frame`, all of it written, is the one to show. The frame it takes the place of is let go of at once where
  /// nothing read it.
  pub fn show(&self, frame: HardwareBufferFrame) {
    let count = self.state.count.fetch_add(1, Ordering::AcqRel) + 1;
    let before = self.state.shown.lock().replace((count, frame));
    // Its lease may run code of the decoder's: not under the lock.
    drop(before);
    self.state.wakers.wake();
  }

  /// The frame to show, where one was shown.
  pub fn shown(&self) -> Option<HardwareBufferFrame> {
    self.state.shown.lock().as_ref().map(|(_, frame)| frame.clone())
  }

  /// How the frames come to the screen, once the renderer has taken one: [`Card`](CardFramesWay::Card), or
  /// [`Nowhere`](CardFramesWay::Nowhere) where it could not open the buffer of the newest one. Nothing is drawn then,
  /// and what decodes gives its frames another way. `None` before the first.
  pub fn way(&self) -> Option<CardFramesWay> {
    self.state.way.get()
  }

  /// What draws the frames says how it found them.
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn found(&self, way: CardFramesWay) {
    self.state.way.set(way);
  }

  pub(crate) fn wakers(&self) -> &FrameWakers {
    &self.state.wakers
  }

  /// How many frames were shown: the version of an image of these frames.
  pub(crate) fn count(&self) -> u64 {
    self.state.count.load(Ordering::Acquire)
  }

  /// The frame to show and which one it is, counted from the first.
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn latest(&self) -> Option<(u64, HardwareBufferFrame)> {
    self.state.shown.lock().clone()
  }

  /// Whether `other` is these same frames.
  #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
  pub(crate) fn same(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.state, &other.state)
  }
}

/// Whether something draws [`HardwareBufferFrames`]: the `wgpu` renderer, once it has a device that does.
static HARDWARE_BUFFER_FRAMES_DRAWN: AtomicBool = AtomicBool::new(false);

/// Told by a renderer that draws [`HardwareBufferFrames`], and by one whose device does not.
pub fn set_hardware_buffer_frames_drawn(drawn: bool) {
  HARDWARE_BUFFER_FRAMES_DRAWN.store(drawn, Ordering::Release);
}

/// Whether the renderer of this program draws [`HardwareBufferFrames`]. It takes Vulkan with
/// `VK_ANDROID_external_memory_android_hardware_buffer` and `samplerYcbcrConversion`. Where this says no, as it does
/// before the first window has its device, a decoder gives its frames in an image of memory
/// (`ImageData::streaming_nv12`), which every renderer draws.
pub fn hardware_buffer_frames_drawn() -> bool {
  HARDWARE_BUFFER_FRAMES_DRAWN.load(Ordering::Acquire)
}
