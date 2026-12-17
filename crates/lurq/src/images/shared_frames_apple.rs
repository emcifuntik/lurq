//! Frames another renderer draws, on macOS and iOS: buffers of the system's (`CVPixelBuffer`, each an `IOSurface`)
//! that lurq makes and the renderer opens as textures of its own device.
//!
//! As on Windows (`shared_frames.rs`), an engine of another version of wgpu, or of Metal with no wgpu, has no type
//! in common with lurq's renderer. A surface of the system's (`IOSurface`) is what two devices share: lurq makes a
//! few buffers of `BGRA` of the size the box that shows them has in physical pixels, and gives them out one at a time
//! ([`SharedFrames::acquire`]); the renderer makes a `MTLTexture` of the buffer's surface on its own device, draws
//! into it and shows it ([`SharedFrame::present_at`] with a value of the frames' `MTLSharedEvent`, which its queue
//! signals). lurq draws them as it draws the frames of a video that stay on the card ([`CvPixelBufferFrames`]), from
//! where they are.
//!
//! A buffer is given out again once nothing of lurq's holds it: no frame waits in it or is shown in it, and no
//! window's texture of it is drawn. When the box changes size, the next buffer given out is of a new set; the frame
//! shown before stays until one of the new set is shown and written.

use std::sync::{
  Arc,
  atomic::{AtomicU64, Ordering},
};

use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_metal::{MTLDevice as _, MTLSharedEvent};
use parking_lot::Mutex;

use super::{CvPixelBufferFrames, ImageData, MacosCvPixelBuffer, NativeImageData};

/// How many buffers a set has by default: one shown, one the renderer draws into, and one a window may still be
/// drawing.
const TEXTURES: usize = 3;

unsafe extern "C" {
  /// CoreVideo's: the surface a buffer is made on, or null for a buffer of memory alone.
  fn CVPixelBufferGetIOSurface(buffer: core_video_sys::pixel_buffer::CVPixelBufferRef) -> *mut std::ffi::c_void;
}

/// Frames another renderer draws, in buffers lurq makes and shares by their surfaces, of the size of the box that
/// shows them: what an engine of another version of wgpu, or of Metal, draws into lurq with. Shown by
/// [`GpuViewport::shared`](crate::components::GpuViewport::shared).
///
/// The renderer, on a thread of its own or in lurq's frames, takes a buffer nothing holds
/// ([`acquire`](Self::acquire)), makes a texture of its [surface](SharedFrame::io_surface) on its device the first
/// time it is given it (`newTextureWithDescriptor:iosurface:plane:`, `BGRA8Unorm`), draws into it, and shows it
/// ([`present_at`](SharedFrame::present_at) with the value its queue signals on the frames'
/// [event](SharedFrame::event), or [`present`](SharedFrame::present) once its card has done the drawing). The
/// buffers hold color encoded as a picture's (sRGB), as the bytes of a screen are: a shader that writes linear color
/// encodes it.
///
/// Its clones are the same frames. On macOS and iOS with the `wgpu` renderer, and on Windows with textures of
/// Direct3D 11. The guide is `docs/src/content/docs/gpu-viewport.md`.
#[derive(Clone)]
pub struct SharedFrames {
  state: Arc<State>,
  frames: CvPixelBufferFrames,
  native: NativeImageData,
}

struct State {
  /// How many buffers a set has.
  textures: usize,
  /// The set of buffers given out now.
  set: Mutex<Option<Set>>,
  /// How many sets were made, the number of the next one.
  sets: AtomicU64,
  /// The event the renderer's queue signals, made with the first buffer given out.
  event: Mutex<Option<SharedEvent>>,
}

/// The frames' event, which lurq reads and the renderer's queue signals, from any thread.
#[derive(Clone)]
struct SharedEvent(Retained<ProtocolObject<dyn MTLSharedEvent>>);

// SAFETY: a shared event of Metal is signalled and read from any thread.
unsafe impl Send for SharedEvent {}
// SAFETY: as above.
unsafe impl Sync for SharedEvent {}

/// A set of buffers of one size.
struct Set {
  number: u64,
  size: (u32, u32),
  buffers: Vec<MacosCvPixelBuffer>,
}

// SAFETY: a buffer of CoreVideo's may be held and let go of from any thread, as `MacosCvPixelBuffer` is.
unsafe impl Send for Set {}

impl Default for SharedFrames {
  fn default() -> Self {
    Self::new()
  }
}

impl SharedFrames {
  /// Frames of three buffers, none made yet: they are made of the box's size once a window has drawn the box.
  pub fn new() -> Self {
    Self::with_textures(TEXTURES)
  }

  /// Frames of `textures` buffers, two at least and eight at most: more let the renderer draw ahead of lurq's
  /// windows, at the cost of the memory of one frame each.
  pub fn with_textures(textures: usize) -> Self {
    let frames = CvPixelBufferFrames::new();
    // The picture's own size says nothing: the box is sized by the layout, and a buffer is drawn at its own size.
    let native = NativeImageData::from_cv_pixel_buffer_frames(1, 1, frames.clone()).shapeless();
    Self {
      state: Arc::new(State {
        textures: textures.clamp(2, 8),
        set: Mutex::new(None),
        sets: AtomicU64::new(0),
        event: Mutex::new(None),
      }),
      frames,
      native,
    }
  }

  /// The frames as a picture of the layout, what a [`GpuViewport`](crate::components::GpuViewport) is made of.
  pub fn image_data(&self) -> ImageData {
    self.native.image_data()
  }

  /// The size of the box that shows the frames, in physical pixels: the size of the buffers
  /// [`acquire`](Self::acquire) gives out. `None` before a window has drawn the box. Where several boxes show the
  /// frames, the one drawn last.
  pub fn size(&self) -> Option<(u32, u32)> {
    self.frames.drawn_size()
  }

  /// A buffer of the box's size that nothing holds now, for the renderer to draw the next frame into. Its buffers are
  /// made the first time, and again when the box has another size. `None` before a window has drawn the box, where
  /// the system makes no buffer of that size or no shared event, and where each buffer is out or still held by lurq
  /// (shown, waiting to be written, or drawn by a window): the renderer skips the frame, or tries again at its next
  /// one.
  pub fn acquire(&self) -> Option<SharedFrame> {
    let size = self.size()?;
    let event = {
      let mut event = self.state.event.lock();
      if event.is_none() {
        let device = objc2_metal::MTLCreateSystemDefaultDevice()?;
        *event = Some(SharedEvent(device.newSharedEvent()?));
      }
      event.clone()?
    };
    let mut set = self.state.set.lock();
    if set.as_ref().is_none_or(|set| set.size != size) {
      let buffers = (0..self.state.textures)
        .map(|_| MacosCvPixelBuffer::bgra(size.0, size.1))
        .collect::<Option<Vec<_>>>()?;
      *set = Some(Set {
        number: self.state.sets.fetch_add(1, Ordering::AcqRel) + 1,
        size,
        buffers,
      });
    }
    let set = set.as_ref()?;
    // A buffer only the set holds: no frame, window or texture of lurq's has it, nor the renderer.
    let index = set.buffers.iter().position(|buffer| buffer.holders() == 1)?;
    Some(SharedFrame {
      frames: self.frames.clone(),
      buffer: set.buffers[index].clone(),
      set: set.number,
      index,
      size,
      event,
    })
  }
}

/// A buffer of [`SharedFrames`] given out for the renderer to draw a frame into. Shown with
/// [`present`](Self::present) or [`present_at`](Self::present_at); dropped unshown, it is given out again.
pub struct SharedFrame {
  frames: CvPixelBufferFrames,
  buffer: MacosCvPixelBuffer,
  set: u64,
  index: usize,
  size: (u32, u32),
  event: SharedEvent,
}

// SAFETY: the buffer and the event are CoreVideo's and Metal's to hold and use from any thread.
unsafe impl Send for SharedFrame {}

impl SharedFrame {
  /// The size of the buffer in pixels: the box's, in physical pixels, when it was given out.
  pub fn size(&self) -> (u32, u32) {
    self.size
  }

  /// Which set of buffers this one is of. The buffers of a set are given out again and again, and the renderer
  /// makes a texture of each once: a set of another number is of new buffers, and those of the set before are let
  /// go of.
  pub fn set(&self) -> u64 {
    self.set
  }

  /// Which buffer of its set this is, counted from 0.
  pub fn index(&self) -> usize {
    self.index
  }

  /// The buffer, a `CVPixelBuffer` of one plane of `BGRA` (`kCVPixelFormatType_32BGRA`) made on a surface of the
  /// system's that Metal makes textures of.
  pub fn pixel_buffer(&self) -> &MacosCvPixelBuffer {
    &self.buffer
  }

  /// The buffer's surface, an `IOSurfaceRef`: a renderer makes a texture of it on its own device with
  /// `MTLDevice::newTextureWithDescriptor:iosurface:plane:` (plane 0, `MTLPixelFormatBGRA8Unorm`, the
  /// buffer's size, usage `RenderTarget` and `ShaderRead`), and wgpu of any version takes that texture through its
  /// hal. The surface is lurq's, held as long as the buffer is: the renderer does not release it.
  pub fn io_surface(&self) -> *mut std::ffi::c_void {
    // SAFETY: the buffer is held by this frame; its surface is read, and is the buffer's while it is.
    unsafe { CVPixelBufferGetIOSurface(self.buffer.as_ptr()) }
  }

  /// The frames' `MTLSharedEvent`: one for all the frames, whose values the renderer chooses, each larger than the
  /// one before. See [`present_at`](Self::present_at).
  pub fn event(&self) -> &ProtocolObject<dyn MTLSharedEvent> {
    &self.event.0
  }

  /// Shows the frame, all of it written: the renderer's card has done its drawing (it waited for its command
  /// buffer, or was called back when it completed). It is drawn from the next frame of each window that shows it.
  pub fn present(self) {
    self.frames.show(self.buffer);
  }

  /// Shows the frame once the frames' [event](Self::event) reaches `value`, which a command buffer of the
  /// renderer's signals after the work that draws it (`encodeSignalEvent:value:`): nothing waits for it, and the
  /// frame before is drawn until then.
  pub fn present_at(self, value: u64) {
    self.frames.show_after(self.buffer, &self.event.0, value);
  }
}

#[cfg(test)]
mod tests {
  use objc2_metal::MTLSharedEvent as _;

  use super::SharedFrames;

  /// What the buffers of the frames are given out and taken back as, and when a frame shown with a value of the
  /// event is the one shown: without a window, as lurq's renderer finds them (`CvPixelBufferFrames::shown`).
  #[test]
  fn buffers_are_given_out_of_the_boxs_size_shown_once_written_and_given_back() {
    let shared = SharedFrames::with_textures(2);
    let frames = shared.frames.clone();
    // No window has drawn the box: no size, nothing given out.
    assert_eq!(shared.size(), None);
    assert!(shared.acquire().is_none());

    frames.drawn_in(64.4, 32.0);
    assert_eq!(shared.size(), Some((65, 32)));
    let Some(first) = shared.acquire() else {
      eprintln!("skipped: no Metal device or no buffer of the system's here");
      return;
    };
    let second = shared.acquire().expect("the second buffer");
    assert!(shared.acquire().is_none(), "both are out");
    assert_eq!((first.size(), first.set(), second.set()), ((65, 32), 1, 1));
    assert_ne!(first.index(), second.index());
    assert!(!first.io_surface().is_null(), "the buffer is made on a surface");
    assert_eq!(first.pixel_buffer().size(), (65, 32));
    // One given out and not shown comes back.
    drop(second);
    let second = shared.acquire().expect("the buffer not shown is given out again");

    // Shown with a value the event has not reached: nothing is shown until it does.
    let event = objc2::Message::retain(first.event());
    first.present_at(1);
    assert!(frames.shown().is_none(), "a frame not written is not shown");
    event.setSignaledValue(1);
    assert_eq!(frames.shown().map(|shown| shown.size()), Some((65, 32)));

    // The second, written, takes its place; the first is given back once nothing holds it.
    second.present();
    let third = shared.acquire().expect("the first buffer, which nothing shows");
    assert!(shared.acquire().is_none(), "the second is shown");

    // The box is resized: a new set of the new size, and the frame before shown until one of it is written.
    drop(third);
    frames.drawn_in(40.0, 20.0);
    let resized = shared.acquire().expect("a buffer of the new size");
    assert_eq!((resized.size(), resized.set()), ((40, 20), 2));
    resized.present_at(2);
    assert_eq!(frames.shown().map(|shown| shown.size()), Some((65, 32)));
    event.setSignaledValue(2);
    assert_eq!(frames.shown().map(|shown| shown.size()), Some((40, 20)));
  }
}
