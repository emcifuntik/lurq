mod app_errors;
#[cfg(feature = "canvas")]
mod canvas;
#[cfg(all(windows, feature = "raster"))]
mod card_copies;
#[cfg(all(windows, feature = "raster"))]
mod card_frames;
#[cfg(all(test, windows, feature = "raster", feature = "media"))]
mod card_frames_tests;
mod covered;
#[cfg(all(test, feature = "raster", any(target_os = "macos", target_os = "ios")))]
mod cv_pixel_buffer_tests;
mod device_loss;
mod device_request;
mod extension;
#[cfg(feature = "perf_profile")]
mod gpu_timing;
mod gradients;
#[cfg(all(feature = "raster", any(target_os = "android", all(windows, test))))]
mod hardware_buffers;
#[cfg(all(test, feature = "raster"))]
mod i420_tests;
mod layers;
#[cfg(all(feature = "raster", any(windows, target_os = "android")))]
mod leases;
#[cfg(all(
  test,
  feature = "raster",
  any(all(windows, feature = "media"), target_os = "macos", target_os = "ios")
))]
mod planes_drawn;
#[cfg(test)]
mod quad_tests;
#[cfg(all(test, windows, feature = "raster"))]
mod shared_frames_tests;
mod surface_proxy;
mod vertex;
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
mod video_color;
#[cfg(all(test, windows, feature = "screenshot"))]
mod viewport_tests;

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
use std::ffi::c_void;
use std::time::Duration;

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
use core_foundation_sys::base::{CFAllocatorRef, CFRelease, OSStatus, kCFAllocatorDefault};
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
use core_foundation_sys::dictionary::CFDictionaryRef;
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
use core_video_sys::pixel_buffer::CVPixelBufferRef;
pub use device_request::WgpuDeviceRequest;
use extension::WgpuFrameExtensionEntry;
pub use extension::{SharedWgpuContext, WgpuAppError, WgpuFrameExtension, WgpuFrameInfo, WgpuViewportRect};
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
use objc2::{rc::Retained, runtime::ProtocolObject};
use raw_window_handle::{DisplayHandle, WindowHandle};
#[cfg(feature = "raster")]
use vertex::ImageInstance;
use vertex::{Globals, GlyphInstance, QuadInstance, QuadVertex};
use wgpu::util::DeviceExt;
pub use wgpu::{
  Backend as WgpuBackend, Backends as WgpuBackends, Features as WgpuFeatures, InstanceFlags as WgpuInstanceFlags,
  Limits as WgpuLimits, MemoryHints as WgpuMemoryHints, PresentMode as WgpuPresentMode,
};

#[cfg(feature = "perf_profile")]
use crate::app::profile_types::RenderProfile;
#[cfg(feature = "screenshot")]
use crate::app::render_engine::RenderFrameCapture;
use crate::{
  app::{
    profile_support::{profile_elapsed, profile_if, profile_scope},
    render_engine::RenderEngine,
  },
  layout::{
    backdrop::BackdropRegion,
    backdrop_reuse::{BackdropInputs, LayerBlurInputs, PaintedDraw, backdrop_regions, group_backdrops},
    opacity_layer::{LayerPlan, LayerStep, TargetSpace},
    render_list::RenderList,
  },
  render::glyph_batch::{GlyphRun, batch_glyph_runs, glyph_runs},
};

struct DynamicBuffer {
  buffer: Option<wgpu::Buffer>,
  capacity: wgpu::BufferAddress,
  usage: wgpu::BufferUsages,
  label: &'static str,
  last_bytes: Vec<u8>,
}

fn changed_byte_range(previous: &[u8], next: &[u8]) -> Option<(usize, usize)> {
  if previous.len() != next.len() {
    return Some((0, next.len()));
  }
  if previous == next {
    return None;
  }

  let start = previous.iter().zip(next).position(|(a, b)| a != b).unwrap_or(0);
  let end = previous
    .iter()
    .zip(next)
    .rposition(|(a, b)| a != b)
    .map(|index| index + 1)
    .unwrap_or(start + 1);
  let aligned_start = start & !3;
  let aligned_end = (end + 3).min(next.len()) & !3;
  Some((aligned_start, aligned_end.max(aligned_start + 4).min(next.len())))
}

impl DynamicBuffer {
  fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
    Self {
      buffer: None,
      capacity: 0,
      usage,
      label,
      last_bytes: Vec::new(),
    }
  }

  fn clear(&mut self) {
    self.buffer = None;
    self.capacity = 0;
    self.last_bytes.clear();
  }

  fn write<T: bytemuck::Pod>(
    &mut self,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: &[T],
  ) -> Option<&wgpu::Buffer> {
    if data.is_empty() {
      return None;
    }

    let bytes = bytemuck::cast_slice(data);
    let required = bytes.len() as wgpu::BufferAddress;
    let mut recreated = false;
    if self.capacity < required {
      self.capacity = required.next_power_of_two().max(256);
      self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(self.label),
        size: self.capacity,
        usage: self.usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      }));
      recreated = true;
    }

    let buffer = self.buffer.as_ref().unwrap();
    if recreated {
      queue.write_buffer(buffer, 0, bytes);
      self.last_bytes.clear();
      self.last_bytes.extend_from_slice(bytes);
    } else if let Some((start, end)) = changed_byte_range(&self.last_bytes, bytes) {
      queue.write_buffer(buffer, start as wgpu::BufferAddress, &bytes[start..end]);
      self.last_bytes.clear();
      self.last_bytes.extend_from_slice(bytes);
    }
    Some(buffer)
  }
}

struct PreparedDraw {
  start: usize,
  count: usize,
}

enum OrderedDraw {
  Rect(usize),
  Glyph(GlyphRun),
  #[cfg(feature = "raster")]
  Image(usize),
}

impl OrderedDraw {
  /// The draw as the inputs of backdrop blurs are told from it.
  fn painted(&self) -> PaintedDraw {
    match *self {
      Self::Rect(index) => PaintedDraw::Rect(index),
      Self::Glyph(GlyphRun { start, count, .. }) => PaintedDraw::Glyphs { start, count },
      #[cfg(feature = "raster")]
      Self::Image(index) => PaintedDraw::Image(index),
    }
  }

  fn glyph_run(&self) -> Option<GlyphRun> {
    match self {
      Self::Glyph(run) => Some(*run),
      _ => None,
    }
  }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ActivePipeline {
  Quad,
  Glyph,
  #[cfg(feature = "raster")]
  Image,
  #[cfg(feature = "raster")]
  Nv12Image,
  #[cfg(feature = "raster")]
  I420Image,
  Layer,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ActiveVertexBuffer {
  CommonQuad,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ActiveIndexBuffer {
  CommonU16,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct ClipGlobalsKey([u32; 28]);

/// A buffer of [`ClipGlobalsCache`], by its place: it holds the globals of one clip at a time, and keeps its place
/// as it is given another's. What is bound to it stays bound to it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct ClipSlot(u32);

#[cfg(feature = "raster")]
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum ImageClipFormat {
  Rgba,
  Nv12,
  I420,
}

#[cfg(feature = "raster")]
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct ImageClipBindGroupKey {
  image_id: u64,
  frame_index: usize,
  clip: ClipSlot,
  format: ImageClipFormat,
}

#[cfg(feature = "raster")]
struct CachedRgbaFrame {
  bind_group: wgpu::BindGroup,
  view: wgpu::TextureView,
  texture: wgpu::Texture,
}

#[cfg(feature = "raster")]
enum CachedImageTexture {
  ExternalRgba {
    bind_group: wgpu::BindGroup,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
    version: u64,
  },
  /// A picture of memory of three planes (I420): gray, and the two of color apart.
  I420 {
    bind_group: wgpu::BindGroup,
    y_view: wgpu::TextureView,
    u_view: wgpu::TextureView,
    v_view: wgpu::TextureView,
    textures: [wgpu::Texture; 3],
    width: u32,
    height: u32,
    frame_index: usize,
    version: u64,
  },
  /// A frame of red, green and blue in a `CVPixelBuffer` (`BGRA`), drawn where it is as a picture is: one view,
  /// of sRGB.
  #[cfg(any(target_os = "macos", target_os = "ios"))]
  CvRgba {
    bind_group: wgpu::BindGroup,
    view: wgpu::TextureView,
    _held: MacosNativeRgbaTexture,
    version: u64,
  },
  Rgba {
    bind_group: wgpu::BindGroup,
    view: wgpu::TextureView,
    texture: wgpu::Texture,
    animation_frames: Option<Vec<CachedRgbaFrame>>,
    width: u32,
    height: u32,
    frame_index: usize,
    version: u64,
  },
  Nv12 {
    bind_group: wgpu::BindGroup,
    /// How the shader makes colors of the samples: the matrix and whether they take the full range, as the
    /// instance's `opacity.zw` tells it (`shaders/yuv.wgsl`). BT.709 of the video range unless a frame says other.
    color: [f32; 2],
    y_view: wgpu::TextureView,
    uv_view: wgpu::TextureView,
    y_texture: wgpu::Texture,
    uv_texture: wgpu::Texture,
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    _macos_native: Option<MacosNativeNv12Texture>,
    width: u32,
    height: u32,
    frame_index: usize,
    version: u64,
  },
  /// The frames of a video that stay on the card: each of its surfaces opened once, and the one that holds the
  /// frame to draw drawn.
  #[cfg(windows)]
  Card(card_frames::Opened),
  /// The frames of a video in its decoder's buffers, the newest of which is read into a texture.
  #[cfg(target_os = "android")]
  HardwareBuffers(hardware_buffers::Picture),
}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
struct MacosNativeNv12Texture {
  _native: crate::images::NativeImageData,
  /// The buffer the textures are of: held for as long as they are drawn, so that what decodes does not write the
  /// next frame into it.
  _buffer: crate::images::MacosCvPixelBuffer,
  _y_cv_texture: CvMetalTexture,
  _uv_cv_texture: CvMetalTexture,
}

/// What a [`CachedImageTexture::CvRgba`] holds for as long as it is drawn: the buffer, and CoreVideo's texture of it.
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
struct MacosNativeRgbaTexture {
  _native: crate::images::NativeImageData,
  _buffer: crate::images::MacosCvPixelBuffer,
  _cv_texture: CvMetalTexture,
}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
struct CvMetalTexture {
  ptr: CVMetalTextureRef,
}

// SAFETY: a `CVMetalTexture` is a CoreFoundation object, whose retain count is atomic, so it may be released on
// another thread than the one that made it. It is only held here, to be released once: its Metal texture is read
// where it is made, and wgpu retains that texture apart. The engine that holds it is moved whole
// (`RenderEngine::take_send`), never shared.
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
unsafe impl Send for CvMetalTexture {}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
impl Drop for CvMetalTexture {
  fn drop(&mut self) {
    unsafe {
      CFRelease(self.ptr.cast());
    }
  }
}

/// The cache CoreVideo makes Metal's textures of a buffer with, for one device.
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
struct CvMetalTextureCache {
  ptr: CVMetalTextureCacheRef,
}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
impl Drop for CvMetalTextureCache {
  fn drop(&mut self) {
    unsafe {
      CFRelease(self.ptr.cast());
    }
  }
}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
thread_local! {
  /// The cache of the device that draws on this thread, with the device it is of.
  static CV_TEXTURE_CACHE: std::cell::RefCell<Option<(usize, CvMetalTextureCache)>> =
    const { std::cell::RefCell::new(None) };
}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
type CVMetalTextureCacheRef = *mut c_void;
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
type CVMetalTextureRef = *mut c_void;

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
  fn CVMetalTextureCacheCreate(
    allocator: CFAllocatorRef,
    cache_attributes: CFDictionaryRef,
    metal_device: *mut c_void,
    texture_attributes: CFDictionaryRef,
    cache_out: *mut CVMetalTextureCacheRef,
  ) -> OSStatus;

  fn CVMetalTextureCacheCreateTextureFromImage(
    allocator: CFAllocatorRef,
    texture_cache: CVMetalTextureCacheRef,
    source_image: CVPixelBufferRef,
    texture_attributes: CFDictionaryRef,
    pixel_format: objc2_metal::MTLPixelFormat,
    width: usize,
    height: usize,
    plane_index: usize,
    texture_out: *mut CVMetalTextureRef,
  ) -> OSStatus;

  fn CVMetalTextureGetTexture(image: CVMetalTextureRef) -> *mut c_void;
}

/// The part of its texture `image` is drawn from: the part it asks for, within the picture's part of the
/// texture where its frames stay on the card and the picture is not all of it.
#[cfg(feature = "raster")]
fn drawn_part(
  cache: &std::collections::HashMap<u64, CachedImageTexture>,
  image: &crate::images::ImageCmd,
) -> ([f32; 2], [f32; 2]) {
  #[cfg(windows)]
  if let Some(CachedImageTexture::Card(opened)) = cache.get(&image.image_id) {
    return opened.part(image.uv_min, image.uv_max);
  }
  let _ = cache;
  (image.uv_min, image.uv_max)
}

#[cfg(feature = "raster")]
impl CachedImageTexture {
  /// Whether it is the textures of a frame that stays on the card, and `image` shows another frame now.
  #[cfg(any(target_os = "macos", target_os = "ios"))]
  fn is_another_frame_of_the_card(&self, image: &crate::images::ImageCmd) -> bool {
    match self {
      Self::Nv12 {
        _macos_native: Some(_),
        version,
        ..
      }
      | Self::CvRgba { version, .. } => *version != image.version,
      _ => false,
    }
  }

  fn is_compatible(&self, image: &crate::images::ImageCmd) -> bool {
    match self {
      Self::ExternalRgba { .. } => false,
      // Frames of a pixel buffer, each drawn at its buffer's own size: another frame is another version
      // (`is_another_frame_of_the_card`).
      #[cfg(any(target_os = "macos", target_os = "ios"))]
      Self::CvRgba { .. } => image
        .native
        .as_ref()
        .is_some_and(|native| native.backend() == crate::images::NativeImageBackend::MacosCvPixelBufferNv12),
      Self::Rgba {
        width,
        height,
        animation_frames,
        ..
      } => {
        image.image_format == crate::images::ImagePixelFormat::Rgba8
          && *width == image.image_width
          && *height == image.image_height
          && animation_frames.as_ref().map(Vec::len) == image.animation_frames.as_ref().map(|frames| frames.len())
          && !is_card_frames(image)
      }
      Self::I420 { width, height, .. } => {
        image.image_format == crate::images::ImagePixelFormat::I420
          && *width == image.image_width
          && *height == image.image_height
      }
      // Frames of memory are not frames of the card, though both are NV12.
      Self::Nv12 { width, height, .. } => {
        image.image_format == crate::images::ImagePixelFormat::Nv12
          && *width == image.image_width
          && *height == image.image_height
          && !is_card_frames(image)
      }
      #[cfg(windows)]
      Self::Card(opened) => {
        card_frames::of(image).is_some_and(|frames| opened.is_of(&frames, (image.image_width, image.image_height)))
      }
      #[cfg(target_os = "android")]
      Self::HardwareBuffers(picture) => hardware_buffers::of(image)
        .is_some_and(|frames| picture.is_of(&frames, (image.image_width, image.image_height))),
    }
  }
}

/// Whether `image` is frames that stay on the card.
#[cfg(feature = "raster")]
fn is_card_frames(image: &crate::images::ImageCmd) -> bool {
  #[cfg(windows)]
  {
    image
      .native
      .as_ref()
      .is_some_and(|native| native.backend() == crate::images::NativeImageBackend::CardFrames)
  }
  #[cfg(target_os = "android")]
  {
    hardware_buffers::of(image).is_some()
  }
  #[cfg(not(any(windows, target_os = "android")))]
  {
    let _ = image;
    false
  }
}

pub struct WgpuRenderEngine {
  #[cfg(feature = "canvas")]
  canvases: Vec<crate::canvas::CanvasHandle>,
  #[cfg(feature = "canvas")]
  canvas_renderer: Option<canvas::Renderer>,
  #[cfg(feature = "canvas")]
  canvas_asset_budget: crate::canvas::CanvasAssetBudget,
  instance: Option<wgpu::Instance>,
  /// How the device is asked for: among which backends, with which flags, features, limits and hints, and on
  /// which card.
  request: WgpuDeviceRequest,
  /// A device made ahead of the engine, which draws with it instead of asking for one; see [`WgpuDevice`]. Or
  /// the device of the app's other windows, which this shares.
  prepared: Option<WgpuDevice>,
  /// Whether the device is this engine's alone, and not the one the engines of the app's other windows share.
  own_device: bool,
  /// The window's physical pixels to one logical pixel, which the extensions are told.
  scale_factor: f32,
  /// Whether what the frame leaves undrawn shows what is under the window; see `RenderEngine::set_transparent`.
  transparent: bool,
  /// Where a transparent window's frames go on Windows: the visual its surface was made on. Kept as long as the
  /// surface is.
  #[cfg(windows)]
  composition: Option<crate::app::composition::WindowComposition>,
  /// The window's layer, where this draws on a thread that may not ask the window for one: its surface is made of it.
  #[cfg(target_os = "macos")]
  window_layer: Option<crate::app::window_layer::WindowLayer>,
  #[cfg(target_os = "macos")]
  resizing: Resizing,
  /// The errors of the app's own calls on the device that no extension was told of yet.
  untold: app_errors::Untold,
  /// Whether the device is lost: the card was reset or taken away.
  lost: std::sync::Arc<std::sync::atomic::AtomicBool>,
  /// How many frames to let pass before a device that was not given is asked for again.
  device_wait: u32,
  /// The device's number in the order of devices and of the views apps give.
  device_number: u64,
  /// Whether the device is of another card than the one a device was lost on, which made none in time.
  displaced: bool,
  /// Whether the device was made while something held the lost one still: it is not a whole one.
  made_while_held: bool,
  /// When that card was last asked whether it makes a device again, and how long until it is asked next.
  #[cfg(not(target_arch = "wasm32"))]
  card_asked: Option<(std::time::Instant, std::time::Duration)>,
  /// Whether that card makes a device again: this engine is to be replaced by one that draws on it.
  card_is_back: bool,
  /// The slots whose views this drew: where the device is lost, their views are let go of.
  #[cfg(feature = "raster")]
  external_slots: Vec<crate::images::WgpuExternalImageWeak>,
  adapter: Option<wgpu::Adapter>,
  device: Option<wgpu::Device>,
  queue: Option<wgpu::Queue>,
  requested_present_mode: wgpu::PresentMode,
  /// The swapchain was waited on ahead of the next frame ([`RenderEngine::frame_slot_taken`]): its acquire does
  /// not wait again. The frame latency object counts what it signals, and a second wait would last a refresh more.
  frame_slot_waited: bool,
  quad_pipeline: Option<wgpu::RenderPipeline>,
  glyph_pipeline: Option<wgpu::RenderPipeline>,
  #[cfg(feature = "raster")]
  image_pipeline: Option<wgpu::RenderPipeline>,
  #[cfg(feature = "raster")]
  nv12_image_pipeline: Option<wgpu::RenderPipeline>,
  /// Pictures of three planes (I420): the NV12 shader with the two of color apart.
  #[cfg(feature = "raster")]
  i420_image_pipeline: Option<wgpu::RenderPipeline>,
  surface: Option<wgpu::Surface<'static>>,
  surface_config: Option<wgpu::SurfaceConfiguration>,
  surface_format: Option<wgpu::TextureFormat>,
  quad_bgl: Option<wgpu::BindGroupLayout>,
  glyph_bgl: Option<wgpu::BindGroupLayout>,
  #[cfg(feature = "raster")]
  image_bgl: Option<wgpu::BindGroupLayout>,
  #[cfg(feature = "raster")]
  nv12_image_bgl: Option<wgpu::BindGroupLayout>,
  #[cfg(feature = "raster")]
  i420_image_bgl: Option<wgpu::BindGroupLayout>,
  #[cfg(feature = "raster")]
  image_sampler: Option<wgpu::Sampler>,
  #[cfg(feature = "raster")]
  image_texture_cache: std::collections::HashMap<u64, CachedImageTexture>,
  /// The textures of the frames of a video that were drawn in the frame before: let go once this one is drawn.
  #[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
  retired_card_frames: Vec<CachedImageTexture>,
  /// The leases of the card's frames that are drawn no more, until the card has finished with them.
  #[cfg(all(feature = "raster", any(windows, target_os = "android")))]
  card_leases: leases::Leases,
  /// What reads a decoder's buffers, once there is one to read; the inner `None` where the device cannot.
  #[cfg(all(feature = "raster", target_os = "android"))]
  hardware_buffer_reader: Option<Option<hardware_buffers::Reader>>,
  /// A device on each of the machine's cards, for frames the renderer's own card does not open.
  #[cfg(all(feature = "raster", windows))]
  card_readers: card_copies::Readers,
  #[cfg(feature = "raster")]
  image_clip_bind_groups: std::collections::HashMap<ImageClipBindGroupKey, wgpu::BindGroup>,
  globals_buffer: Option<wgpu::Buffer>,
  clip_globals: ClipGlobalsCache,
  quad_clip_bind_groups: std::collections::HashMap<ClipSlot, wgpu::BindGroup>,
  glyph_clip_bind_groups: std::collections::HashMap<ClipSlot, wgpu::BindGroup>,
  gradients: Option<gradients::Gradients>,
  last_globals_bytes: Vec<u8>,
  last_gradient_bytes: Vec<u8>,
  atlas_texture: Option<wgpu::Texture>,
  atlas_view: Option<wgpu::TextureView>,
  atlas_sampler: Option<wgpu::Sampler>,
  atlas_size: (u32, u32),
  atlas_version: u64,
  #[cfg(feature = "perf_profile")]
  last_profile: RenderProfile,
  #[cfg(feature = "perf_profile")]
  last_layer_profile: crate::app::profile_types::LayerProfile,
  #[cfg(feature = "perf_profile")]
  profile_context: Option<crate::app::profiler::ProfileContext>,
  /// GPU time of frames rendered while a profiling session is active.
  #[cfg(feature = "perf_profile")]
  gpu_timer: gpu_timing::GpuTimer,
  quad_bind_group: Option<wgpu::BindGroup>,
  glyph_bind_group: Option<wgpu::BindGroup>,
  vertex_buffer: Option<wgpu::Buffer>,
  index_buffer: Option<wgpu::Buffer>,
  rect_instance_buffer: DynamicBuffer,
  glyph_instance_buffer: DynamicBuffer,
  #[cfg(feature = "raster")]
  image_instance_buffer: DynamicBuffer,
  scratch_rect_instances: Vec<QuadInstance>,
  scratch_rect_draws: Vec<PreparedDraw>,
  scratch_gradient_data: Vec<[f32; 4]>,
  scratch_glyph_instances: Vec<GlyphInstance>,
  #[cfg(feature = "raster")]
  scratch_image_instances: Vec<ImageInstance>,
  scratch_ordered_draws: Vec<(usize, OrderedDraw)>,
  layer_plan: LayerPlan,
  /// Offscreen targets of faded subtrees; created by the first frame that
  /// has one.
  layer_compositor: Option<layers::LayerCompositor>,
  scratch_layer_slots: Vec<Option<usize>>,
  scratch_blur_slots: Vec<Option<layers::BlurSlots>>,
  scratch_backdrop_slots: Vec<Option<layers::BackdropSlots>>,
  scratch_backdrop_regions: Vec<Option<BackdropRegion>>,
  /// What each backdrop blur of the frame reads, to tell whether its kept
  /// result is still the blur of it.
  backdrop_inputs: BackdropInputs,
  layer_blur_inputs: LayerBlurInputs,
  width: u32,
  height: u32,
  frame_extensions: Vec<WgpuFrameExtensionEntry>,
  /// Whether the surface's texture can be copied from; `false` on WebGL.
  surface_copies: bool,
  /// A test draws as on such a surface; see `without_surface_copies`.
  #[cfg(test)]
  deny_surface_copies: bool,
  /// What a frame that is read back is painted into where it cannot; see `surface_proxy`.
  surface_proxy: Option<surface_proxy::SurfaceProxy>,
  #[cfg(feature = "screenshot")]
  pending_frame_capture: Option<RenderFrameCapture>,
}

fn default_backends() -> WgpuBackends {
  #[cfg(windows)]
  {
    WgpuBackends::DX12
  }
  #[cfg(not(windows))]
  {
    WgpuBackends::all()
  }
}

fn instance_descriptor(backends: WgpuBackends, flags: wgpu::InstanceFlags) -> wgpu::InstanceDescriptor {
  let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
  descriptor.backends = backends;
  descriptor.flags = flags;
  // lurq waits for the frame latency object itself; see `wait_for_frame_latency`.
  descriptor.backend_options.dx12.latency_waitable_object = wgpu::Dx12UseFrameLatencyWaitableObject::DontWait;
  descriptor
}

/// The instances of wgpu the program has, by the backends each was made among and the flags it was made with.
#[cfg(not(target_arch = "wasm32"))]
static INSTANCES: std::sync::Mutex<Vec<(WgpuBackends, wgpu::InstanceFlags, wgpu::Instance)>> =
  std::sync::Mutex::new(Vec::new());

/// The flags an instance is made with: those asked for, and over them what the environment says for this run
/// (`WGPU_DEBUG`, `WGPU_VALIDATION` and wgpu's others), each of which turns one flag on or off.
fn instance_flags(asked: wgpu::InstanceFlags) -> wgpu::InstanceFlags {
  asked.with_env()
}

/// The instance among `backends` with the flags of the build, as an engine that was told nothing asks for.
#[cfg(all(test, not(target_arch = "wasm32")))]
fn new_instance(backends: WgpuBackends) -> wgpu::Instance {
  new_instance_with(backends, wgpu::InstanceFlags::from_build_config())
}

/// The instance of wgpu among `backends`: one for the program, which every engine and every device made
/// ahead shares.
///
/// Each engine had its own, and so each window. Under Vulkan a program with two of them alive ended with an
/// access violation when one was let go of, on the card this was run on, each time it was tried; one
/// instance with a device for each window does not. Under Direct3D 12 either way holds. Engines that ask for
/// other flags have another instance: an app says the same flags to each of its engines.
#[cfg(not(target_arch = "wasm32"))]
fn new_instance_with(backends: WgpuBackends, flags: wgpu::InstanceFlags) -> wgpu::Instance {
  let flags = instance_flags(flags);
  let mut instances = INSTANCES.lock().unwrap();
  if let Some((.., instance)) = instances
    .iter()
    .find(|(among, with, _)| *among == backends && *with == flags)
  {
    return instance.clone();
  }
  let instance = wgpu::Instance::new(instance_descriptor(backends, flags));
  instances.push((backends, flags, instance.clone()));
  instance
}

/// After a device is lost, an instance of Direct3D 12 alone is made anew for what takes the device's place,
/// as it was before the instance was shared: what it knows of the cards is from before the loss. One that
/// may draw through Vulkan is kept, for a second one beside it is what ends the program there.
#[cfg(not(target_arch = "wasm32"))]
fn forget_instances_after_a_loss() {
  INSTANCES
    .lock()
    .unwrap()
    .retain(|(among, ..)| among.contains(WgpuBackends::VULKAN));
}

#[cfg(target_arch = "wasm32")]
fn new_instance_with(backends: WgpuBackends, flags: wgpu::InstanceFlags) -> wgpu::Instance {
  wgpu::Instance::new(instance_descriptor(backends, instance_flags(flags)))
}

/// The instance of a page. Whether a browser has WebGPU is known only once it was asked for an adapter, and an
/// instance is of one kind from the start: with the `webgl` feature the browser is asked first, and the instance
/// is WebGL's when it has no WebGPU.
#[cfg(target_arch = "wasm32")]
async fn new_page_instance(backends: WgpuBackends, flags: wgpu::InstanceFlags) -> wgpu::Instance {
  #[cfg(feature = "webgl")]
  return wgpu::util::new_instance_with_webgpu_detection(instance_descriptor(backends, instance_flags(flags))).await;
  #[cfg(not(feature = "webgl"))]
  new_instance_with(backends, flags)
}

/// The device asked of `adapter` with lurq's own hints, as an engine that was told nothing asks for it.
#[cfg(test)]
fn device_descriptor(
  adapter: &wgpu::Adapter,
  optional_features: wgpu::Features,
  optional_limits: &wgpu::Limits,
) -> wgpu::DeviceDescriptor<'static> {
  device_descriptor_with(
    adapter,
    optional_features,
    optional_limits,
    &WgpuDeviceRequest::new().memory_hints,
  )
}

/// The device an engine asks `adapter` for: the optional features and limits as far as the adapter has them,
/// and how its memory is asked of the card.
fn device_descriptor_with(
  adapter: &wgpu::Adapter,
  optional_features: wgpu::Features,
  optional_limits: &wgpu::Limits,
  memory_hints: &wgpu::MemoryHints,
) -> wgpu::DeviceDescriptor<'static> {
  // A frame of a video that stays on the card is an NV12 texture, where the card has them.
  #[cfg(all(windows, feature = "raster"))]
  // Under Vulkan such a frame is a texture of Direct3D given to it by its handle, which wgpu takes where the
  // driver has `VK_KHR_external_memory_win32`, without being asked.
  let optional_features = optional_features | wgpu::Features::TEXTURE_FORMAT_NV12;
  // A frame of ten bits that stays on the card is two planes of 16-bit unorm.
  #[cfg(all(any(target_os = "macos", target_os = "ios"), feature = "raster"))]
  let optional_features = optional_features | wgpu::Features::TEXTURE_FORMAT_16BIT_NORM;
  #[cfg_attr(not(feature = "perf_profile"), allow(unused_mut))]
  let mut required_features = adapter.features() & optional_features;
  // Measures GPU time while a profiling session is active.
  #[cfg(feature = "perf_profile")]
  {
    required_features |= gpu_timing::GpuTimer::requested_features(adapter);
  }
  wgpu::DeviceDescriptor {
    label: Some("lurq"),
    required_features,
    required_limits: optional_limits.clone().or_worse_values_from(&adapter.limits()),
    memory_hints: memory_hints.clone(),
    ..Default::default()
  }
}

/// How long after an engine went to another card the card a device was lost on is first asked whether it
/// makes a device again, and the longest between two such questions: each takes the time of making a device.
#[cfg(not(target_arch = "wasm32"))]
const CARD_ASKED_FIRST: std::time::Duration = std::time::Duration::from_secs(3);
#[cfg(not(target_arch = "wasm32"))]
const CARD_ASKED_AT_MOST: std::time::Duration = std::time::Duration::from_secs(60);

/// A GPU device made ahead of the engine that draws with it.
///
/// An engine asks for its device when it draws the first frame and waits for
/// the answer. A browser answers through a promise, which a page cannot wait
/// for: there the app awaits [`WgpuDevice::request`] before it starts its
/// window, and gives the device to each engine with
/// [`WgpuRenderEngine::with_device`]. Elsewhere this is optional: it moves
/// the wait off the first frame.
///
/// In a browser the device is the one of the page's canvas, the canvas the
/// window then draws to: WebGPU's where the browser has it, and with the
/// `webgl` feature WebGL2's where it has not. [`WgpuDevice::backend`] says
/// which.
///
/// A device that is lost (its card was reset or taken away) is made again, once for all the engines that
/// share it: the engine that takes the place of a lost one asks this for its device, and is given another.
/// Not in a browser, where a device is not waited for.
///
/// ```no_run
/// # async fn start() {
/// use lurq::app::{
///   Tree,
///   wgpu_render::{WgpuDevice, WgpuRenderEngine},
/// };
///
/// let device = WgpuDevice::request().await.expect("a GPU device");
/// let mut tree = Tree::new();
/// tree.set_render_engine_factory(move || Box::new(WgpuRenderEngine::new().with_device(device.clone())));
/// # }
/// ```
#[derive(Clone)]
pub struct WgpuDevice {
  /// The device as it is now: another one after a loss, and none while the card gives none.
  made: std::sync::Arc<parking_lot::Mutex<Option<MadeDevice>>>,
  /// Whether the card the device was lost on makes a device again, as an engine on another card found: the
  /// device of the other card is let go of for one of that card.
  back: std::sync::Arc<std::sync::atomic::AtomicBool>,
  /// How the device was asked for, and is asked for again.
  request: WgpuDeviceRequest,
  backend: WgpuBackend,
  /// The surface of the page's canvas, which the adapter was asked for, until the engine that draws to the
  /// canvas takes it.
  #[cfg(target_arch = "wasm32")]
  surface: std::rc::Rc<std::cell::RefCell<Option<wgpu::Surface<'static>>>>,
}

/// The number of a device that was just made, in the order of devices and of the views apps give: a view
/// given before the device was made is not of it.
fn device_number() -> u64 {
  #[cfg(feature = "raster")]
  {
    crate::images::next_in_order()
  }
  #[cfg(not(feature = "raster"))]
  {
    0
  }
}

/// A device with what it was made of, and what says that it is lost.
#[derive(Clone)]
struct MadeDevice {
  instance: wgpu::Instance,
  adapter: wgpu::Adapter,
  device: wgpu::Device,
  queue: wgpu::Queue,
  lost: std::sync::Arc<std::sync::atomic::AtomicBool>,
  /// The device's number in the order of devices and of the views apps give.
  number: u64,
  /// Whether it is of another card than the one a device was lost on, which made none in time.
  displaced: bool,
  /// Whether it was made while something held the lost device still: it is not a whole one.
  while_held: bool,
  /// The errors of the app's own calls on it that no extension was told of yet.
  untold: app_errors::Untold,
}

/// Why [`WgpuDevice::request`] has no device: no adapter (a browser without WebGPU), or one that refused the device.
#[derive(Clone, Debug)]
pub struct WgpuDeviceError(String);

impl std::fmt::Display for WgpuDeviceError {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    formatter.write_str(&self.0)
  }
}

impl std::error::Error for WgpuDeviceError {}

impl WgpuDevice {
  /// Asks for a device as an engine does for its first frame, with the default backends, features and limits.
  pub async fn request() -> Result<Self, WgpuDeviceError> {
    Self::request_with(default_backends()).await
  }

  /// [`Self::request`] among `backends` only. In a browser, `WgpuBackends::GL` asks for WebGL2 also where there
  /// is WebGPU, and `WgpuBackends::BROWSER_WEBGPU` for WebGPU alone.
  pub async fn request_with(backends: WgpuBackends) -> Result<Self, WgpuDeviceError> {
    Self::request_as(WgpuDeviceRequest::new().backends(backends)).await
  }

  /// Asks for a device as `request` says: its backends, the flags of its instance, its optional features and
  /// limits, how its memory is asked for and the card it is on. An engine given the device
  /// ([`WgpuRenderEngine::with_device`]) draws as the device was asked for, whatever the engine was told.
  pub async fn request_as(request: WgpuDeviceRequest) -> Result<Self, WgpuDeviceError> {
    #[cfg(not(target_arch = "wasm32"))]
    let made = Self::ask(&request).await?;
    #[cfg(target_arch = "wasm32")]
    let (made, surface) = Self::ask(&request).await?;
    Ok(Self {
      backend: made.adapter.get_info().backend,
      // In a browser nothing of wgpu's goes to another thread, and this is shared as on any system.
      #[allow(clippy::arc_with_non_send_sync)]
      made: std::sync::Arc::new(parking_lot::Mutex::new(Some(made))),
      back: std::sync::Arc::default(),
      request,
      #[cfg(target_arch = "wasm32")]
      surface: std::rc::Rc::new(std::cell::RefCell::new(Some(surface))),
    })
  }

  /// The device an engine made for itself, to be shared with the engines of the app's other windows.
  #[cfg(not(target_arch = "wasm32"))]
  fn of_engine(made: MadeDevice, request: WgpuDeviceRequest) -> Self {
    Self {
      backend: made.adapter.get_info().backend,
      made: std::sync::Arc::new(parking_lot::Mutex::new(Some(made))),
      back: std::sync::Arc::default(),
      request,
    }
  }

  /// Asks for an adapter and its device as `request` says, as an engine does for its first frame.
  #[cfg(not(target_arch = "wasm32"))]
  async fn ask(request: &WgpuDeviceRequest) -> Result<MadeDevice, WgpuDeviceError> {
    let instance = request.instance();
    // After a loss, the card the device was lost on is asked first, and waited for a little.
    let describe = |adapter: &wgpu::Adapter| request.describe(adapter);
    let (adapter, device, queue, displaced, while_held) =
      match device_loss::the_card_again(&instance, None, describe).await {
        device_loss::Again::Card(adapter, device, queue, held) => (adapter, device, queue, false, held),
        device_loss::Again::Wait => {
          return Err(WgpuDeviceError(
            "the card a device was lost on makes none yet".to_owned(),
          ));
        }
        device_loss::Again::Elsewhere(adapter, device, queue) => (adapter, device, queue, true, false),
        device_loss::Again::Unasked => {
          let (adapter, device, queue) = Self::ask_of(&instance, None, request).await?;
          (adapter, device, queue, false, false)
        }
      };
    let lost = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let untold = app_errors::Untold::default();
    // Where it is lost, the engines that draw with it are replaced, and are given another.
    device_loss::watch(&device, &lost, &adapter, &untold);
    Ok(MadeDevice {
      instance,
      adapter,
      device,
      queue,
      lost,
      number: device_number(),
      displaced,
      while_held,
      untold,
    })
  }

  /// Asks for an adapter among `backends` for the page's canvas, and its device.
  #[cfg(target_arch = "wasm32")]
  async fn ask(request: &WgpuDeviceRequest) -> Result<(MadeDevice, wgpu::Surface<'static>), WgpuDeviceError> {
    // WebGL gives a device for a canvas, so the page's canvas is there before the device is.
    #[cfg(target_arch = "wasm32")]
    let (instance, surface) = {
      let instance = new_page_instance(request.backends, request.instance_flags).await;
      let canvas = crate::app::web_canvas::page_canvas()
        .ok_or_else(|| WgpuDeviceError("the page has no document to put a canvas in".to_owned()))?;
      // The handles are given as a window's are: wgpu's own implementation takes no canvas without a display
      // handle, which `SurfaceTarget::Canvas` leaves out. The surface keeps its own reference to the canvas.
      let value: &wasm_bindgen::JsValue = &canvas;
      let window = raw_window_handle::WebCanvasWindowHandle::new(std::ptr::NonNull::from(value).cast());
      let display = raw_window_handle::WebDisplayHandle::new();
      let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
          raw_display_handle: Some(display.into()),
          raw_window_handle: window.into(),
        })
      }
      .map_err(|error| WgpuDeviceError(format!("the page's canvas cannot be drawn to: {error}")))?;
      (instance, surface)
    };
    let (adapter, device, queue) = Self::ask_of(&instance, Some(&surface), request).await?;
    let lost = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let untold = app_errors::Untold::default();
    // A device lost here is not made again; what the app does wrong on it ends nothing.
    device_loss::watch(&device, &lost, &adapter, &untold);
    let made = MadeDevice {
      instance,
      adapter,
      device,
      queue,
      lost,
      number: device_number(),
      displaced: false,
      while_held: false,
      untold,
    };
    Ok((made, surface))
  }

  /// The adapter of `instance` that draws to `surface`, or any where there is none to draw to yet, and its
  /// device.
  async fn ask_of(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
    request: &WgpuDeviceRequest,
  ) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), WgpuDeviceError> {
    let adapter = request
      .adapter(instance, surface)
      .await
      .map_err(|error| WgpuDeviceError(format!("no suitable GPU adapter found: {error}")))?;
    let (device, queue) = device_request::device_of(&adapter, &request.describe(&adapter))
      .await
      .map_err(|error| WgpuDeviceError(format!("failed to create device: {error}")))?;
    Ok((adapter, device, queue))
  }

  /// The device as it is now. One that is lost is let go of and another asked for, once for all that share
  /// this; `None` while the card gives none, as Direct3D says it does not while anything holds the lost one.
  /// One of another card, taken because the first card made none in time, is let go of the same way once
  /// an engine found that the first card makes a device again.
  fn current(&self) -> Option<MadeDevice> {
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut made = self.made.lock();
    #[cfg(not(target_arch = "wasm32"))]
    {
      let back = self.back.swap(false, std::sync::atomic::Ordering::AcqRel);
      if made.as_ref().is_some_and(|made| {
        device_loss::is_lost(&made.device, &made.lost) || (back && (made.displaced || made.while_held))
      }) {
        *made = None;
      }
      if made.is_none() {
        *made = pollster::block_on(Self::ask(&self.request)).ok();
      }
    }
    made.clone()
  }

  /// What the device draws through: `WgpuBackend::BrowserWebGpu` or `WgpuBackend::Gl` in a browser.
  pub fn backend(&self) -> WgpuBackend {
    self.backend
  }
}

/// A device the engines of an app's windows share: one an engine on the thread that draws them asked for itself,
/// as long as one of them draws with it.
#[cfg(not(target_arch = "wasm32"))]
struct SharedDevice {
  request: WgpuDeviceRequest,
  backend: WgpuBackend,
  made: std::sync::Weak<parking_lot::Mutex<Option<MadeDevice>>>,
  back: std::sync::Weak<std::sync::atomic::AtomicBool>,
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
  /// The devices the engines on this thread share, by what they were asked for with.
  static SHARED_DEVICES: std::cell::RefCell<Vec<SharedDevice>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(not(target_arch = "wasm32"))]
impl WgpuDevice {
  /// The device another engine on this thread draws with, asked for as `request` says, while one does.
  fn shared(request: &WgpuDeviceRequest) -> Option<Self> {
    SHARED_DEVICES.with_borrow_mut(|shared| {
      shared.retain(|device| device.made.strong_count() > 0);
      let device = shared.iter().find(|device| device.request.same(request))?;
      Some(Self {
        made: device.made.upgrade()?,
        back: device.back.upgrade()?,
        request: request.clone(),
        backend: device.backend,
      })
    })
  }

  /// Offers this device to the engines made on this thread after it, while one draws with it.
  fn share(&self) {
    SHARED_DEVICES.with_borrow_mut(|shared| {
      shared.push(SharedDevice {
        request: self.request.clone(),
        backend: self.backend,
        made: std::sync::Arc::downgrade(&self.made),
        back: std::sync::Arc::downgrade(&self.back),
      })
    });
  }
}

/// Runs `call` on an extension as the app's: as the engine of the device numbered `number` (a view it gives a slot
/// is of that device), and in error scopes of `device` where there is one that lives, whose errors the extension
/// is told of after the call.
fn run_extension(
  entry: &mut WgpuFrameExtensionEntry,
  device: Option<&wgpu::Device>,
  untold: &app_errors::Untold,
  number: u64,
  call: impl FnOnce(&mut dyn WgpuFrameExtension),
) {
  let extension = &mut *entry.extension;
  #[cfg(feature = "raster")]
  let within = |run: &mut dyn FnMut()| crate::images::for_device(number, run);
  #[cfg(not(feature = "raster"))]
  let within = |run: &mut dyn FnMut()| {
    let _ = number;
    run()
  };
  let mut call = Some(call);
  let mut run = || {
    if let Some(call) = call.take() {
      call(&mut *extension)
    }
  };
  let errors = match device {
    Some(device) => app_errors::caught(device, untold, || within(&mut run)).1,
    None => {
      app_errors::apps(|| within(&mut run));
      Vec::new()
    }
  };
  for error in &errors {
    app_errors::apps(|| entry.extension.error(error));
  }
}

impl Default for WgpuRenderEngine {
  fn default() -> Self {
    WgpuRenderEngine::new()
  }
}

impl WgpuRenderEngine {
  pub fn new() -> Self {
    Self {
      #[cfg(feature = "canvas")]
      canvases: Vec::new(),
      #[cfg(feature = "canvas")]
      canvas_renderer: None,
      #[cfg(feature = "canvas")]
      canvas_asset_budget: Default::default(),
      instance: None,
      request: WgpuDeviceRequest::new(),
      prepared: None,
      own_device: false,
      scale_factor: 1.0,
      transparent: false,
      #[cfg(windows)]
      composition: None,
      #[cfg(target_os = "macos")]
      window_layer: None,
      #[cfg(target_os = "macos")]
      resizing: Resizing::default(),
      untold: app_errors::Untold::default(),
      lost: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
      device_wait: 0,
      device_number: 0,
      displaced: false,
      made_while_held: false,
      #[cfg(not(target_arch = "wasm32"))]
      card_asked: None,
      card_is_back: false,
      #[cfg(feature = "raster")]
      external_slots: Vec::new(),
      adapter: None,
      device: None,
      queue: None,
      requested_present_mode: wgpu::PresentMode::Fifo,
      frame_slot_waited: false,
      quad_pipeline: None,
      glyph_pipeline: None,
      #[cfg(feature = "raster")]
      image_pipeline: None,
      #[cfg(feature = "raster")]
      nv12_image_pipeline: None,
      #[cfg(feature = "raster")]
      i420_image_pipeline: None,
      surface: None,
      surface_config: None,
      surface_format: None,
      quad_bgl: None,
      glyph_bgl: None,
      #[cfg(feature = "raster")]
      image_bgl: None,
      #[cfg(feature = "raster")]
      nv12_image_bgl: None,
      #[cfg(feature = "raster")]
      i420_image_bgl: None,
      #[cfg(feature = "raster")]
      image_sampler: None,
      #[cfg(feature = "raster")]
      image_texture_cache: std::collections::HashMap::new(),
      #[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
      retired_card_frames: Vec::new(),
      #[cfg(all(feature = "raster", any(windows, target_os = "android")))]
      card_leases: leases::Leases::default(),
      #[cfg(all(feature = "raster", target_os = "android"))]
      hardware_buffer_reader: None,
      #[cfg(all(feature = "raster", windows))]
      card_readers: card_copies::Readers::default(),
      #[cfg(feature = "raster")]
      image_clip_bind_groups: std::collections::HashMap::new(),
      globals_buffer: None,
      clip_globals: ClipGlobalsCache::default(),
      quad_clip_bind_groups: std::collections::HashMap::new(),
      glyph_clip_bind_groups: std::collections::HashMap::new(),
      gradients: None,
      last_globals_bytes: Vec::new(),
      last_gradient_bytes: Vec::new(),
      atlas_texture: None,
      atlas_view: None,
      atlas_sampler: None,
      atlas_size: (0, 0),
      atlas_version: 0,
      #[cfg(feature = "perf_profile")]
      last_profile: RenderProfile::default(),
      #[cfg(feature = "perf_profile")]
      last_layer_profile: Default::default(),
      #[cfg(feature = "perf_profile")]
      profile_context: None,
      #[cfg(feature = "perf_profile")]
      gpu_timer: gpu_timing::GpuTimer::new(),
      quad_bind_group: None,
      glyph_bind_group: None,
      vertex_buffer: None,
      index_buffer: None,
      rect_instance_buffer: DynamicBuffer::new("lurq_ordered_rect_instances", wgpu::BufferUsages::VERTEX),
      glyph_instance_buffer: DynamicBuffer::new("lurq_ordered_glyph_instances", wgpu::BufferUsages::VERTEX),
      #[cfg(feature = "raster")]
      image_instance_buffer: DynamicBuffer::new("lurq_image_instances", wgpu::BufferUsages::VERTEX),
      scratch_rect_instances: Vec::new(),
      scratch_rect_draws: Vec::new(),
      scratch_gradient_data: Vec::new(),
      scratch_glyph_instances: Vec::new(),
      #[cfg(feature = "raster")]
      scratch_image_instances: Vec::new(),
      scratch_ordered_draws: Vec::new(),
      layer_plan: LayerPlan::default(),
      layer_compositor: None,
      scratch_layer_slots: Vec::new(),
      scratch_blur_slots: Vec::new(),
      scratch_backdrop_slots: Vec::new(),
      scratch_backdrop_regions: Vec::new(),
      backdrop_inputs: BackdropInputs::default(),
      layer_blur_inputs: LayerBlurInputs::default(),
      width: 800,
      height: 600,
      frame_extensions: Vec::new(),
      surface_copies: true,
      #[cfg(test)]
      deny_surface_copies: false,
      surface_proxy: None,
      #[cfg(feature = "screenshot")]
      pending_frame_capture: None,
    }
  }

  /// Opacity-layer textures the engine keeps pooled.
  #[cfg(all(test, feature = "screenshot"))]
  pub(crate) fn layer_texture_count(&self) -> usize {
    self
      .layer_compositor
      .as_ref()
      .map_or(0, layers::LayerCompositor::texture_count)
  }

  /// Backdrop blurs the last frame put back from a kept texture, then the
  /// textures kept.
  #[cfg(all(test, feature = "screenshot"))]
  pub(crate) fn backdrop_reuse(&self) -> (usize, usize) {
    self.layer_compositor.as_ref().map_or((0, 0), |compositor| {
      let (reused, kept, _) = compositor.backdrop_stats();
      (reused, kept)
    })
  }

  /// Select backends before rendering the first frame. Instance creation is lazy,
  /// so excluded backend loaders are never initialized by this engine.
  ///
  /// Windows defaults to DX12: independent Vulkan instances can race in the
  /// platform loader during concurrent window teardown. Other platforms retain
  /// wgpu's full backend selection. Vulkan remains an explicit opt-in on Windows.
  /// Panics if this engine has already initialized a GPU instance.
  pub fn with_backends(mut self, backends: WgpuBackends) -> Self {
    assert!(self.instance.is_none(), "select WGPU backends before rendering");
    self.request.backends = backends;
    self
  }

  /// The flags of wgpu's instance: its validation, the debug layer of the backend, and the others. Without this
  /// they are the build's (`WgpuInstanceFlags::from_build_config()`): a build with debug assertions validates
  /// and has the debug layer, which on Direct3D 12 costs memory and time, and another has neither. An app that
  /// measures a debug build gives `WgpuInstanceFlags::empty()`, and one that looks for a fault of drawing in a
  /// release build `WgpuInstanceFlags::debugging()`.
  ///
  /// wgpu's environment variables are applied over what is given here, for one run: `WGPU_VALIDATION=0`,
  /// `WGPU_DEBUG=1` and the others turn a flag off or on.
  ///
  /// Give every engine of an app the same flags: the engines share one instance and one device where they ask
  /// alike. Panics if this engine has already initialized a GPU instance.
  pub fn with_instance_flags(mut self, flags: WgpuInstanceFlags) -> Self {
    assert!(self.instance.is_none(), "give the WGPU instance flags before rendering");
    self.request.instance_flags = flags;
    self
  }

  /// How the device asks the card for memory. lurq's default is `WgpuMemoryHints::MemoryUsage`: small blocks,
  /// taken as they are needed, for a UI keeps a few MiB on the card. wgpu's own default,
  /// `WgpuMemoryHints::Performance`, takes large blocks ahead, which on Direct3D 12 was about 180 MB of a
  /// window's memory that nothing used; an app that keeps much on the card and wants them gives it here.
  /// Panics if this engine has already initialized a GPU instance.
  pub fn with_memory_hints(mut self, hints: WgpuMemoryHints) -> Self {
    assert!(self.instance.is_none(), "give the WGPU memory hints before rendering");
    self.request.memory_hints = hints;
    self
  }

  /// The graphics card this draws on, on a machine with more than one: by the power it takes, or by its
  /// identifier ([`GraphicsCard`](crate::app::GraphicsCard)). Without this the system chooses.
  ///
  /// A window that shows a decoder's frames is put on the decoder's card with
  /// `GraphicsCard::Luid(..)`, and the frames are drawn where they are. Where no card of the identifier draws
  /// to the window, the system's choice is taken. After a device is lost, what takes its place is made on the
  /// card it was lost on, as before.
  /// Panics if this engine has already initialized a GPU instance.
  pub fn with_graphics_card(mut self, card: crate::app::GraphicsCard) -> Self {
    assert!(self.instance.is_none(), "choose the graphics card before rendering");
    self.request.card = card;
    self
  }

  /// Draws with a device made ahead ([`WgpuDevice::request`]) instead of
  /// asking for one at the first frame: what a browser needs, where the
  /// engine cannot wait for the device. The backends, instance flags, optional
  /// features and limits, memory hints and graphics card are then the device's
  /// ([`WgpuDevice::request_as`]), not this engine's.
  /// Panics if this engine has already initialized a GPU instance.
  pub fn with_device(mut self, device: WgpuDevice) -> Self {
    assert!(self.instance.is_none(), "give the WGPU device before rendering");
    self.prepared = Some(device);
    self
  }

  /// Draws as on a surface whose texture cannot be copied from, as WebGL's: a frame that is read back is
  /// painted beside the surface.
  #[cfg(all(test, feature = "screenshot"))]
  pub(crate) fn without_surface_copies(mut self) -> Self {
    self.deny_surface_copies = true;
    self
  }

  /// Draws with a device of this engine's own, where it would share the one the engines of the app's other windows
  /// draw with. An engine made without [`with_device`](Self::with_device) takes the device of another engine on
  /// its thread that was asked for among the same backends with the same optional features and limits, while one
  /// draws with it, and asks for one otherwise: so a view of one device can be shown in every window of the app.
  /// A device of its own is for a window that must not wait on the others' work, or that draws on another card.
  /// In a browser there is one window and its device is given.
  pub fn with_own_device(mut self) -> Self {
    self.own_device = true;
    self
  }

  pub fn with_frame_extension(mut self, extension: impl WgpuFrameExtension + 'static) -> Self {
    self.add_frame_extension(extension);
    self
  }

  pub fn with_optional_device_features(mut self, features: WgpuFeatures) -> Self {
    self.request.features |= features;
    self
  }

  pub fn with_optional_device_limits(mut self, limits: WgpuLimits) -> Self {
    self.request.limits = limits;
    self
  }

  pub fn with_present_mode(mut self, present_mode: WgpuPresentMode) -> Self {
    self.requested_present_mode = present_mode;
    self
  }

  /// How many charged bytes of uploaded Canvas images and text this renderer
  /// keeps between frames; 64 MiB by default. See [`CanvasAssetBudget`] for
  /// how a frame that needs more is handled.
  ///
  /// [`CanvasAssetBudget`]: crate::canvas::CanvasAssetBudget
  #[cfg(feature = "canvas")]
  pub fn with_canvas_asset_budget(mut self, budget: crate::canvas::CanvasAssetBudget) -> Self {
    self.canvas_asset_budget = budget;
    self
  }

  pub fn add_frame_extension(&mut self, extension: impl WgpuFrameExtension + 'static) {
    self
      .frame_extensions
      .push(WgpuFrameExtensionEntry::new(Box::new(extension)));
  }

  fn shared_context(&self) -> Option<SharedWgpuContext> {
    Some(SharedWgpuContext {
      instance: self.instance.clone()?,
      adapter: self.adapter.clone()?,
      device: self.device.clone()?,
      queue: self.queue.clone()?,
      surface_format: self.surface_format?,
      number: self.device_number,
    })
  }

  fn prepare_frame_extensions(&mut self, list: &RenderList) {
    if self.frame_extensions.is_empty() {
      return;
    }
    let Some(gpu) = self.shared_context() else {
      return;
    };
    let frame = WgpuFrameInfo::new(list, self.width, self.height, self.scale_factor);
    // What the app did wrong on the device outside the extensions' calls since the last frame.
    let untold = self.untold.take();
    for entry in &mut self.frame_extensions {
      if !entry.initialized {
        run_extension(
          entry,
          Some(&gpu.device),
          &self.untold,
          self.device_number,
          |extension| extension.initialize(&gpu),
        );
        entry.initialized = true;
      }
      for error in &untold {
        app_errors::apps(|| entry.extension.error(error));
      }
      run_extension(
        entry,
        Some(&gpu.device),
        &self.untold,
        self.device_number,
        |extension| extension.prepare(&gpu, frame),
      );
    }
  }

  /// Tells each extension that was initialized that its device is lost, once, and lets go of the views of
  /// that device in the slots this drew: an extension that was told lets go of what it made, and what it
  /// left in a slot is held by nothing of the app's.
  fn tell_extensions_of_loss(&mut self) {
    for entry in &mut self.frame_extensions {
      if entry.initialized && !entry.told_lost {
        entry.told_lost = true;
        // Nothing is asked of a device that is lost: no scope is pushed on it.
        run_extension(entry, None, &self.untold, self.device_number, |extension| {
          extension.device_lost()
        });
      }
    }
    #[cfg(feature = "raster")]
    for slot in self.external_slots.drain(..) {
      if let Some(slot) = slot.upgrade() {
        slot.forget_view_of(self.device_number);
      }
    }
  }

  fn release_gpu_resources(&mut self) {
    if let Some(device) = &self.device {
      device_loss::asked(device, Some(&self.lost), wgpu::PollType::Poll);
    }

    // An engine whose device is lost is let go of before it draws again: its extensions are told here.
    let lost = self.device_is_lost();
    if lost {
      self.tell_extensions_of_loss();
    }
    let device = self.device.clone().filter(|_| !lost);
    for entry in &mut self.frame_extensions {
      if entry.initialized {
        run_extension(entry, device.as_ref(), &self.untold, self.device_number, |extension| {
          extension.shutdown()
        });
        entry.initialized = false;
      }
    }

    #[cfg(feature = "raster")]
    {
      self.image_texture_cache.clear();
      self.image_clip_bind_groups.clear();
    }
    // What the images were read with and from goes when the card has done with it, before the device goes.
    #[cfg(all(feature = "raster", target_os = "android"))]
    {
      self.hardware_buffer_reader = None;
      match &self.queue {
        Some(queue) if !lost => self.card_leases.let_go_after(queue),
        _ => self.card_leases.let_go(),
      }
    }
    self.clip_globals.clear();
    self.quad_clip_bind_groups.clear();
    self.glyph_clip_bind_groups.clear();

    self.quad_bind_group = None;
    self.glyph_bind_group = None;
    self.layer_compositor = None;
    #[cfg(feature = "raster")]
    {
      self.image_sampler = None;
      self.image_bgl = None;
      self.nv12_image_bgl = None;
      self.i420_image_bgl = None;
      self.image_pipeline = None;
      self.nv12_image_pipeline = None;
      self.i420_image_pipeline = None;
    }

    self.vertex_buffer = None;
    self.index_buffer = None;
    self.rect_instance_buffer.clear();
    self.glyph_instance_buffer.clear();
    #[cfg(feature = "raster")]
    self.image_instance_buffer.clear();
    self.globals_buffer = None;
    self.gradients = None;
    self.surface_proxy = None;
    self.last_globals_bytes.clear();
    self.last_gradient_bytes.clear();
    self.atlas_view = None;
    self.atlas_texture = None;
    self.atlas_sampler = None;

    self.quad_pipeline = None;
    self.glyph_pipeline = None;
    self.quad_bgl = None;
    self.glyph_bgl = None;

    self.surface_config = None;
    self.surface = None;
    #[cfg(windows)]
    {
      self.composition = None;
    }
    self.frame_slot_waited = false;
    self.surface_format = None;
    #[cfg(feature = "canvas")]
    {
      self.canvas_renderer = None;
    }
    #[cfg(feature = "perf_profile")]
    self.gpu_timer.release();
    self.queue = None;
    self.device = None;
    self.adapter = None;
  }

  /// The window's surface. `drawing` is the backend of the device that draws to it, where there is one already
  /// (one given, the app's other windows', or this engine's from before).
  fn create_surface(
    &mut self,
    window: WindowHandle<'_>,
    display: DisplayHandle<'_>,
    drawing: Option<wgpu::Backend>,
  ) -> wgpu::Surface<'static> {
    // The page's canvas has its surface since the device was asked for.
    #[cfg(target_arch = "wasm32")]
    if let Some(surface) = self
      .prepared
      .as_ref()
      .and_then(|prepared| prepared.surface.borrow_mut().take())
    {
      return surface;
    }
    #[cfg(windows)]
    if let Some(surface) = self.create_composition_surface(window, drawing) {
      return surface;
    }
    #[cfg(not(windows))]
    let _ = drawing;
    #[cfg(target_os = "macos")]
    if let Some(layer) = &self.window_layer {
      let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer.as_ptr());
      // SAFETY: a live `CAMetalLayer`, which the surface holds.
      return unsafe { self.instance.as_ref().unwrap().create_surface_unsafe(target) }.unwrap();
    }
    let handles = WindowDisplayPair { window, display };
    let surface_target = unsafe { wgpu::SurfaceTargetUnsafe::from_display_and_window(&handles, &handles) }.unwrap();
    unsafe { self.instance.as_ref().unwrap().create_surface_unsafe(surface_target) }.unwrap()
  }

  /// A transparent window's surface on Windows, under Direct3D 12: on a visual of the window's composition, which
  /// takes the frame's alpha, where a surface made for the window's `HWND` is opaque. `None` for any other window,
  /// and where the composition cannot be made: the window is then drawn opaque, on its page (`presents_alpha`).
  #[cfg(windows)]
  fn create_composition_surface(
    &mut self,
    window: WindowHandle<'_>,
    drawing: Option<wgpu::Backend>,
  ) -> Option<wgpu::Surface<'static>> {
    self.composition = None;
    // A visual's surface is Direct3D 12's alone: a device of another backend has nothing to draw to it with.
    let dx12 = match drawing {
      Some(backend) => backend == wgpu::Backend::Dx12,
      None => self.request.backends.contains(WgpuBackends::DX12),
    };
    if !self.transparent || !dx12 {
      return None;
    }
    let raw_window_handle::RawWindowHandle::Win32(handle) = window.as_raw() else {
      return None;
    };
    let hwnd = windows::Win32::Foundation::HWND(handle.hwnd.get() as *mut _);
    let composition = match crate::app::composition::WindowComposition::new(hwnd) {
      Ok(composition) => composition,
      Err(error) => {
        tracing::warn!(target: "lurq::render", %error, "a transparent window's composition was not made; it is drawn opaque");
        return None;
      }
    };
    // Safety: the visual is a live `IDCompositionVisual`, which the surface holds a reference to.
    let surface = unsafe {
      self
        .instance
        .as_ref()?
        .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(composition.visual_raw()))
    };
    match surface {
      Ok(surface) => {
        self.composition = Some(composition);
        Some(surface)
      }
      Err(error) => {
        tracing::warn!(target: "lurq::render", %error, "a transparent window's surface was not made; it is drawn opaque");
        None
      }
    }
  }

  /// Tells the compositor what wgpu changed as it configured the surface: the swap chain it set on the visual, and on
  /// macOS the layer's settings.
  fn surface_configured(&self) {
    #[cfg(target_os = "macos")]
    crate::app::window_layer::commit_layer_changes();
    #[cfg(windows)]
    if let Some(composition) = &self.composition
      && let Err(error) = composition.commit()
    {
      tracing::warn!(target: "lurq::render", %error, "a transparent window's frames were not given to the compositor");
    }
  }

  fn configure_surface(
    &mut self,
    surface: wgpu::Surface<'static>,
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
  ) -> wgpu::TextureFormat {
    let caps = surface.get_capabilities(adapter);
    let format = self
      .surface_format
      .filter(|format| caps.formats.contains(format))
      .or_else(|| {
        caps
          .formats
          .iter()
          .copied()
          .find(|format| format.remove_srgb_suffix() == *format)
      })
      .unwrap_or(caps.formats[0]);
    let target_format = render_target_format(format);

    // A backdrop blur and a capture copy the frame out of the surface's texture, where that can be copied
    // from. WebGL's cannot: there a frame that is read is painted beside the surface; see `surface_proxy`.
    self.surface_copies = caps.usages.contains(wgpu::TextureUsages::COPY_SRC);
    #[cfg(test)]
    if self.deny_surface_copies {
      self.surface_copies = false;
    }
    let config = wgpu::SurfaceConfiguration {
      usage: if self.surface_copies {
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
      } else {
        wgpu::TextureUsages::RENDER_ATTACHMENT
      },
      format,
      width: self.width.max(1),
      height: self.height.max(1),
      present_mode: supported_present_mode(self.requested_present_mode, &caps.present_modes),
      alpha_mode: surface_alpha_mode(&caps.alpha_modes, self.transparent),
      view_formats: if target_format == format {
        vec![]
      } else {
        vec![target_format]
      },
      desired_maximum_frame_latency: SURFACE_FRAME_LATENCY,
      color_space: wgpu::SurfaceColorSpace::Auto,
    };
    surface.configure(device, &config);
    self.surface = Some(surface);
    self.surface_configured();
    self.frame_slot_waited = false;
    self.surface_config = Some(config);
    self.surface_format = Some(format);
    target_format
  }

  /// Whether the next `render` reconfigures the surface to the latest `resize`.
  fn surface_size_pending(&self) -> bool {
    self
      .surface_config
      .as_ref()
      .is_some_and(|config| (config.width, config.height) != (self.width, self.height))
  }

  /// Whether the frame about to be drawn is shown with the window's new size, in the transaction that gives the
  /// window that size (`WindowTransaction`): on the main thread as the transaction says, on the render thread where
  /// its present is left to the main thread (`RenderEngine::leave_present`). Tells the layer. `None` where the
  /// frame is to be drawn later.
  #[cfg(target_os = "macos")]
  fn show_with_the_window(&mut self) -> Option<bool> {
    use crate::app::window_layer::Shown;
    let left = std::mem::take(&mut self.resizing.leave_present);
    // One that was left and not taken goes, and its drawable with it: wgpu gives no other while it is out.
    self.resizing.present = None;
    let resized = self.surface_size_pending();
    let resizing = &mut self.resizing;
    resizing.with_window = false;
    // SAFETY: the layer is asked for its size and told how it presents, which wgpu asks it at each acquire; nothing
    // else of the surface is touched.
    if let Some(surface) = &self.surface
      && let Some(surface) = unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }
    {
      let layer = surface.render_layer().lock();
      let with_window = match resizing.transaction.shown(&layer, resized) {
        // The window is not on the screen before its first frame, which has no size to be shown with.
        _ if !resizing.has_shown => false,
        Shown::Apart => left,
        Shown::WithTheWindow => true,
        Shown::Later => return None,
      };
      resizing.with_window = with_window;
      if layer.presentsWithTransaction() != with_window {
        layer.setPresentsWithTransaction(with_window);
      }
    }
    resizing.settled = if resizing.with_window {
      0
    } else {
      resizing.settled.saturating_add(1)
    };
    Some(resizing.with_window)
  }

  /// How many frames may wait for the display: see [`SURFACE_FRAME_LATENCY`]. A frame that is shown with the window's
  /// new size waits for the transaction it is in beside the one on the screen, and with one more drawable the next
  /// is not held up by the two. A window whose content moves draws other frames between two sizes, and the surface is
  /// not configured again for each: it goes back once the size stays.
  fn frame_latency(&self) -> u32 {
    #[cfg(target_os = "macos")]
    if self.resizing.settled < Resizing::SETTLED {
      return SURFACE_FRAME_LATENCY + 1;
    }
    SURFACE_FRAME_LATENCY
  }

  /// Reconfigures the surface once for however many `resize` calls arrived since the last frame.
  fn apply_pending_surface_size(&mut self) {
    let resized = self.surface_size_pending();
    let latency = self.frame_latency();
    let another_latency = self
      .surface_config
      .as_ref()
      .is_some_and(|config| config.desired_maximum_frame_latency != latency);
    if !resized && !another_latency {
      return;
    }
    if let (Some(config), Some(device), Some(surface)) = (&mut self.surface_config, &self.device, &self.surface) {
      config.width = self.width;
      config.height = self.height;
      config.desired_maximum_frame_latency = latency;
      surface.configure(device, config);
    }
    self.surface_configured();
    if !resized {
      return;
    }
    // A window of another size has other pixels behind its glass.
    if let Some(compositor) = self.layer_compositor.as_mut() {
      compositor.forget_backdrops();
    }
  }

  /// On another card than the one a device was lost on, asks that card from time to time whether it makes a
  /// device again, less and less often. Once it does, this engine is to be replaced: the one that takes its
  /// place draws on that card, where the frames of a decoder on it stay, and the window is drawn by the
  /// card it was drawn by before the loss.
  ///
  /// And with a device made while something held the lost one still, which is not a whole one, sees whether
  /// the lost one is gone: this engine is to be replaced then too, by one with a device made after it.
  #[cfg(not(target_arch = "wasm32"))]
  fn look_for_the_card(&mut self) {
    if self.card_is_back {
      return;
    }
    if self.made_while_held && !device_loss::a_lost_device_is_held() {
      self.card_is_back = true;
      if let Some(given) = &self.prepared {
        given.back.store(true, std::sync::atomic::Ordering::Release);
      }
      return;
    }
    if !self.displaced {
      return;
    }
    let Some((asked, every)) = self.card_asked else {
      return;
    };
    if asked.elapsed() < every {
      return;
    }
    self.card_asked = Some((std::time::Instant::now(), (every * 2).min(CARD_ASKED_AT_MOST)));
    let Some(instance) = self.instance.clone() else {
      return;
    };
    let request = self.request.clone();
    let describe = move |adapter: &wgpu::Adapter| request.describe(adapter);
    if pollster::block_on(device_loss::the_card_gives(&instance, describe)) {
      self.card_is_back = true;
      // A device this was given is let go of for one of that card, for all that share it.
      if let Some(given) = &self.prepared {
        given.back.store(true, std::sync::atomic::Ordering::Release);
      }
    }
  }

  /// Whether the device this draws with is lost.
  fn device_is_lost(&self) -> bool {
    self
      .device
      .as_ref()
      .is_some_and(|device| device_loss::is_lost(device, &self.lost))
  }

  /// Asks for the adapter that draws to `surface` and its device, and waits for them. `None` where a device
  /// was lost in this program and the card gives none yet: it is asked for again some frames later.
  #[cfg(not(target_arch = "wasm32"))]
  fn request_device(&mut self, surface: &wgpu::Surface<'static>) -> Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    // After a loss, the card the device was lost on is asked first, and waited for a little: asked for any
    // card, the window would go to another one while something of the app holds the lost device still.
    let request = self.request.clone();
    let describe = move |adapter: &wgpu::Adapter| request.describe(adapter);
    let instance = self.instance.clone().unwrap();
    match pollster::block_on(device_loss::the_card_again(&instance, Some(surface), describe)) {
      device_loss::Again::Card(adapter, device, queue, held) => {
        self.made_while_held = held;
        return Some((adapter, device, queue));
      }
      device_loss::Again::Wait => return None,
      device_loss::Again::Elsewhere(adapter, device, queue) => {
        self.displaced = true;
        return Some((adapter, device, queue));
      }
      device_loss::Again::Unasked => {}
    }
    let adapter = pollster::block_on(self.request.adapter(&instance, Some(surface)));
    if adapter.is_err() && device_loss::happened() {
      return None;
    }
    let adapter = adapter.expect("no suitable GPU adapter found");
    let made = pollster::block_on(device_request::device_of(&adapter, &self.request.describe(&adapter)));
    if made.is_err() && device_loss::happened() {
      return None;
    }
    let (device, queue) = made.expect("failed to create device");
    Some((adapter, device, queue))
  }

  /// A browser answers through a promise, which a frame cannot wait for.
  #[cfg(target_arch = "wasm32")]
  fn request_device(
    &mut self,
    _surface: &wgpu::Surface<'static>,
  ) -> Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    panic!(
      "in a browser the GPU device comes from a promise: await `WgpuDevice::request()` before the window starts and \
       give the device with `WgpuRenderEngine::with_device`"
    );
  }

  fn ensure_initialized(&mut self, window: WindowHandle<'_>, display: DisplayHandle<'_>) {
    if self.device.is_some() && self.surface.is_some() {
      return;
    }

    // A device that was not given is not asked for in every frame.
    if self.device_wait > 0 {
      self.device_wait -= 1;
      return;
    }

    // The device of the app's other windows, where one draws with a device asked for as this one would be.
    #[cfg(not(target_arch = "wasm32"))]
    let shared = self.prepared.is_none() && !self.own_device && self.device.is_none() && {
      self.prepared = WgpuDevice::shared(&self.request);
      self.prepared.is_some()
    };
    // A device this was given, as it is now: another one where the first was lost.
    let given = match &self.prepared {
      Some(prepared) if self.device.is_none() => match prepared.current() {
        Some(made) => Some(made),
        None => {
          self.device_wait = 15;
          return;
        }
      },
      _ => None,
    };
    if self.instance.is_none() {
      self.instance = Some(match &given {
        Some(made) => made.instance.clone(),
        None => self.request.instance(),
      });
    }
    let drawing = given
      .as_ref()
      .map(|made| &made.adapter)
      .or(self.adapter.as_ref())
      .map(|adapter| adapter.get_info().backend);
    let surface = self.create_surface(window, display, drawing);
    // A device of another window whose card cannot draw to this one's: this window asks for one of its own.
    #[cfg(not(target_arch = "wasm32"))]
    if shared
      && given
        .as_ref()
        .is_some_and(|made| !made.adapter.is_surface_supported(&surface))
    {
      drop(surface);
      self.prepared = None;
      self.instance = None;
      self.own_device = true;
      return self.ensure_initialized(window, display);
    }

    if let (Some(adapter), Some(device)) = (self.adapter.clone(), self.device.clone()) {
      self.configure_surface(surface, &adapter, &device);
      return;
    }

    let (adapter, device, queue) = match given {
      Some(made) => {
        // All that share the device lose it together, and are told of the app's errors on it together.
        self.lost = made.lost;
        self.untold = made.untold;
        self.device_number = made.number;
        self.displaced = made.displaced;
        self.made_while_held = made.while_held;
        (made.adapter, made.device, made.queue)
      }
      None => {
        let Some(made) = self.request_device(&surface) else {
          self.device_wait = 15;
          return;
        };
        // The device is this engine's own: where it is lost, another engine takes this one's place.
        device_loss::watch(&made.1, &self.lost, &made.0, &self.untold);
        self.device_number = device_number();
        // And the device of the engines of the app's other windows made after this one.
        #[cfg(not(target_arch = "wasm32"))]
        if !self.own_device {
          let device = WgpuDevice::of_engine(
            MadeDevice {
              instance: self.instance.clone().expect("the instance the device was asked of"),
              adapter: made.0.clone(),
              device: made.1.clone(),
              queue: made.2.clone(),
              lost: self.lost.clone(),
              number: self.device_number,
              displaced: self.displaced,
              while_held: self.made_while_held,
              untold: self.untold.clone(),
            },
            self.request.clone(),
          );
          device.share();
          self.prepared = Some(device);
        }
        made
      }
    };
    // On another card than the one a device was lost on: that card is looked for from here.
    #[cfg(not(target_arch = "wasm32"))]
    if self.displaced {
      self.card_asked = Some((std::time::Instant::now(), CARD_ASKED_FIRST));
    }
    // What decodes a video decodes on the card this draws on, and its frames stay there.
    #[cfg(all(windows, feature = "raster"))]
    if !card_frames::announce(&device) {
      card_frames::announce_vulkan(&device, &adapter);
    }
    // On Metal the buffer the system's decoder gives is drawn where it is.
    #[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
    crate::images::set_cv_pixel_buffer_frames_drawn(unsafe { device.as_hal::<wgpu_hal::api::Metal>() }.is_some());
    #[cfg(all(feature = "raster", target_os = "android"))]
    hardware_buffers::announce(&device);

    let format = self.configure_surface(surface, &adapter, &device);
    let config = self.surface_config.as_ref().unwrap();

    // --- Quad pipeline ---
    // The gradients are a storage buffer, or a texture where the device has no storage buffers.
    let gradients_in_texture = gradients::in_texture(&device);
    let quad_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("lurq_quad_bgl"),
      entries: &[
        wgpu::BindGroupLayoutEntry {
          binding: 0,
          visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
          ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
          },
          count: None,
        },
        gradients::layout_entry(gradients_in_texture),
      ],
    });

    let quad_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
      label: Some("lurq_quad_shader"),
      source: wgpu::ShaderSource::Wgsl(gradients::quad_shader(gradients_in_texture)),
    });

    let quad_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
      label: Some("lurq_quad_pl"),
      bind_group_layouts: &[Some(&quad_bgl)],
      immediate_size: 0,
    });

    let quad_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("lurq_quad_pipeline"),
      layout: Some(&quad_pipeline_layout),
      vertex: wgpu::VertexState {
        module: &quad_shader,
        entry_point: Some("vs_main"),
        buffers: &[Some(QuadVertex::desc()), Some(QuadInstance::desc())],
        compilation_options: Default::default(),
      },
      fragment: Some(wgpu::FragmentState {
        module: &quad_shader,
        entry_point: Some("fs_main"),
        targets: &[Some(wgpu::ColorTargetState {
          format,
          blend: Some(wgpu::BlendState::ALPHA_BLENDING),
          write_mask: wgpu::ColorWrites::ALL,
        })],
        compilation_options: Default::default(),
      }),
      primitive: wgpu::PrimitiveState {
        topology: wgpu::PrimitiveTopology::TriangleList,
        ..Default::default()
      },
      depth_stencil: None,
      multisample: wgpu::MultisampleState::default(),
      multiview_mask: None,
      cache: None,
    });

    // --- Glyph pipeline ---
    let glyph_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("lurq_glyph_bgl"),
      entries: &[
        wgpu::BindGroupLayoutEntry {
          binding: 0,
          visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
          ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
          },
          count: None,
        },
        wgpu::BindGroupLayoutEntry {
          binding: 1,
          visibility: wgpu::ShaderStages::FRAGMENT,
          ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
          },
          count: None,
        },
        wgpu::BindGroupLayoutEntry {
          binding: 2,
          visibility: wgpu::ShaderStages::FRAGMENT,
          ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
          count: None,
        },
      ],
    });

    let glyph_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
      label: Some("lurq_glyph_shader"),
      source: wgpu::ShaderSource::Wgsl(include_str!("shaders/glyph.wgsl").into()),
    });

    let glyph_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
      label: Some("lurq_glyph_pl"),
      bind_group_layouts: &[Some(&glyph_bgl)],
      immediate_size: 0,
    });

    let glyph_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("lurq_glyph_pipeline"),
      layout: Some(&glyph_pipeline_layout),
      vertex: wgpu::VertexState {
        module: &glyph_shader,
        entry_point: Some("vs_main"),
        buffers: &[Some(QuadVertex::desc()), Some(GlyphInstance::desc())],
        compilation_options: Default::default(),
      },
      fragment: Some(wgpu::FragmentState {
        module: &glyph_shader,
        entry_point: Some("fs_main"),
        targets: &[Some(wgpu::ColorTargetState {
          format,
          blend: Some(wgpu::BlendState::ALPHA_BLENDING),
          write_mask: wgpu::ColorWrites::ALL,
        })],
        compilation_options: Default::default(),
      }),
      primitive: wgpu::PrimitiveState {
        topology: wgpu::PrimitiveTopology::TriangleList,
        ..Default::default()
      },
      depth_stencil: None,
      multisample: wgpu::MultisampleState::default(),
      multiview_mask: None,
      cache: None,
    });

    // --- Image pipeline ---
    #[cfg(feature = "raster")]
    let (
      image_pipeline,
      nv12_image_pipeline,
      image_bgl,
      nv12_image_bgl,
      image_sampler,
      i420_image_pipeline,
      i420_image_bgl,
    ) = {
      use vertex::ImageInstance;
      let image_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("lurq_image_bgl"),
        entries: &[
          wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
              ty: wgpu::BufferBindingType::Uniform,
              has_dynamic_offset: false,
              min_binding_size: None,
            },
            count: None,
          },
          wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
              sample_type: wgpu::TextureSampleType::Float { filterable: true },
              view_dimension: wgpu::TextureViewDimension::D2,
              multisampled: false,
            },
            count: None,
          },
          wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
          },
        ],
      });
      let nv12_image_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("lurq_nv12_image_bgl"),
        entries: &[
          wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
              ty: wgpu::BufferBindingType::Uniform,
              has_dynamic_offset: false,
              min_binding_size: None,
            },
            count: None,
          },
          wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
              sample_type: wgpu::TextureSampleType::Float { filterable: true },
              view_dimension: wgpu::TextureViewDimension::D2,
              multisampled: false,
            },
            count: None,
          },
          wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
              sample_type: wgpu::TextureSampleType::Float { filterable: true },
              view_dimension: wgpu::TextureViewDimension::D2,
              multisampled: false,
            },
            count: None,
          },
          wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
          },
        ],
      });
      let image_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("lurq_image_shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/image.wgsl").into()),
      });
      let nv12_image_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("lurq_nv12_image_shader"),
        source: wgpu::ShaderSource::Wgsl(
          // After the shader: its `diagnostic` directive is first in the module.
          concat!(
            include_str!("shaders/image_nv12.wgsl"),
            include_str!("shaders/yuv.wgsl")
          )
          .into(),
        ),
      });
      let image_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lurq_image_pl"),
        bind_group_layouts: &[Some(&image_bgl)],
        immediate_size: 0,
      });
      let nv12_image_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lurq_nv12_image_pl"),
        bind_group_layouts: &[Some(&nv12_image_bgl)],
        immediate_size: 0,
      });
      let image_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lurq_image_pipeline"),
        layout: Some(&image_pipeline_layout),
        vertex: wgpu::VertexState {
          module: &image_shader,
          entry_point: Some("vs_main"),
          buffers: &[Some(QuadVertex::desc()), Some(ImageInstance::desc())],
          compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
          module: &image_shader,
          entry_point: Some("fs_main"),
          targets: &[Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
          })],
          compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
          topology: wgpu::PrimitiveTopology::TriangleList,
          ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
      });
      let nv12_image_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lurq_nv12_image_pipeline"),
        layout: Some(&nv12_image_pipeline_layout),
        vertex: wgpu::VertexState {
          module: &nv12_image_shader,
          entry_point: Some("vs_main"),
          buffers: &[Some(QuadVertex::desc()), Some(ImageInstance::desc())],
          compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
          module: &nv12_image_shader,
          entry_point: Some("fs_main"),
          targets: &[Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
          })],
          compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
          topology: wgpu::PrimitiveTopology::TriangleList,
          ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
      });
      // Three planes: the gray and the two of color apart, each a texture of one channel.
      let i420_image_bgl = {
        let plane = |binding| wgpu::BindGroupLayoutEntry {
          binding,
          visibility: wgpu::ShaderStages::FRAGMENT,
          ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
          },
          count: None,
        };
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
          label: Some("lurq_i420_image_bgl"),
          entries: &[
            wgpu::BindGroupLayoutEntry {
              binding: 0,
              visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
              ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
              },
              count: None,
            },
            plane(1),
            plane(2),
            plane(3),
            wgpu::BindGroupLayoutEntry {
              binding: 4,
              visibility: wgpu::ShaderStages::FRAGMENT,
              ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
              count: None,
            },
          ],
        })
      };
      let i420_image_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("lurq_i420_image_shader"),
        source: wgpu::ShaderSource::Wgsl(i420_shader_source().into()),
      });
      let i420_image_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lurq_i420_image_pl"),
        bind_group_layouts: &[Some(&i420_image_bgl)],
        immediate_size: 0,
      });
      let i420_image_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lurq_i420_image_pipeline"),
        layout: Some(&i420_image_pipeline_layout),
        vertex: wgpu::VertexState {
          module: &i420_image_shader,
          entry_point: Some("vs_main"),
          buffers: &[Some(QuadVertex::desc()), Some(ImageInstance::desc())],
          compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
          module: &i420_image_shader,
          entry_point: Some("fs_main"),
          targets: &[Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
          })],
          compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
          topology: wgpu::PrimitiveTopology::TriangleList,
          ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
      });
      let image_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("lurq_image_sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        ..Default::default()
      });
      (
        image_pipeline,
        nv12_image_pipeline,
        image_bgl,
        nv12_image_bgl,
        image_sampler,
        i420_image_pipeline,
        i420_image_bgl,
      )
    };

    // --- Persistent uniform/storage buffers ---
    let globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
      label: Some("lurq_globals"),
      contents: bytemuck::bytes_of(&Globals::unclipped(config.width as f32, config.height as f32)),
      usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });

    let mut gradients = gradients::Gradients::new(&device);
    gradients.write(&queue, &[[0.0; 4]]);

    let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
      label: Some("lurq_atlas_sampler"),
      mag_filter: wgpu::FilterMode::Linear,
      min_filter: wgpu::FilterMode::Linear,
      ..Default::default()
    });

    let quad_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("lurq_quad_bg"),
      layout: &quad_bgl,
      entries: &[
        wgpu::BindGroupEntry {
          binding: 0,
          resource: globals_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
          binding: 1,
          resource: gradients.binding(),
        },
      ],
    });

    // --- Shared vertex/index buffers ---
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
      label: Some("lurq_quad_verts"),
      contents: bytemuck::cast_slice(&QuadVertex::CORNERS),
      usage: wgpu::BufferUsages::VERTEX,
    });

    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
      label: Some("lurq_quad_idx"),
      contents: bytemuck::cast_slice(&QuadVertex::INDICES),
      usage: wgpu::BufferUsages::INDEX,
    });

    #[cfg(feature = "perf_profile")]
    self.gpu_timer.configure(&adapter, &device, &queue);
    self.adapter = Some(adapter);
    self.device = Some(device);
    self.queue = Some(queue);
    self.quad_pipeline = Some(quad_pipeline);
    self.glyph_pipeline = Some(glyph_pipeline);
    #[cfg(feature = "raster")]
    {
      self.image_pipeline = Some(image_pipeline);
      self.nv12_image_pipeline = Some(nv12_image_pipeline);
      self.i420_image_pipeline = Some(i420_image_pipeline);
    }
    self.quad_bgl = Some(quad_bgl);
    self.glyph_bgl = Some(glyph_bgl);
    #[cfg(feature = "raster")]
    {
      self.image_bgl = Some(image_bgl);
      self.nv12_image_bgl = Some(nv12_image_bgl);
      self.i420_image_bgl = Some(i420_image_bgl);
    }
    #[cfg(feature = "raster")]
    {
      self.image_sampler = Some(image_sampler);
    }
    self.globals_buffer = Some(globals_buffer);
    self.gradients = Some(gradients);
    self.atlas_sampler = Some(atlas_sampler);
    self.quad_bind_group = Some(quad_bind_group);
    self.vertex_buffer = Some(vertex_buffer);
    self.index_buffer = Some(index_buffer);
  }

  /// The texture a frame is drawn into when the surface gives none and a capture waits for that frame: AppKit hands
  /// out no drawable while the window is occluded, and the capture would otherwise wait until it shows again.
  #[cfg_attr(not(feature = "screenshot"), allow(unused_variables))]
  fn offscreen_capture_target(
    &self,
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
  ) -> Option<FrameTarget> {
    #[cfg(feature = "screenshot")]
    if self.pending_frame_capture.is_some() {
      return Some(FrameTarget::Offscreen(device.create_texture(
        &wgpu::TextureDescriptor {
          label: Some("lurq_offscreen_capture_frame"),
          size: wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
          },
          mip_level_count: 1,
          sample_count: 1,
          dimension: wgpu::TextureDimension::D2,
          format: config.format,
          usage: config.usage,
          view_formats: &config.view_formats,
          texture_binding_view_dimension: None,
        },
      )));
    }
    None
  }
}

/// How many frames may wait for the display. One keeps input closest to the screen. On iOS that gives the layer
/// two drawables, and a frame then waits for the one on screen to come back: measured on an iPhone, every
/// present took two refreshes, 30 frames a second on a 60 Hz display.
#[cfg(not(target_os = "ios"))]
const SURFACE_FRAME_LATENCY: u32 = 1;
#[cfg(target_os = "ios")]
const SURFACE_FRAME_LATENCY: u32 = 2;

fn supported_present_mode(requested: wgpu::PresentMode, supported: &[wgpu::PresentMode]) -> wgpu::PresentMode {
  match requested {
    wgpu::PresentMode::AutoVsync | wgpu::PresentMode::AutoNoVsync => requested,
    requested if supported.contains(&requested) => requested,
    _ => wgpu::PresentMode::Fifo,
  }
}

/// wgpu-core's own frame timeout for `get_current_texture`.
const FRAME_LATENCY_WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// Waits until a DX12 swap chain is ready for the next frame, before `get_current_texture`, for at most
/// `timeout`. Returns whether it is: false on a timeout, on other backends, and when the surface has no swap
/// chain yet.
///
/// With wgpu's default `Dx12UseFrameLatencyWaitableObject::Wait`, `get_current_texture` waits on the
/// swap chain's frame latency object while it holds the device's fence lock. That wait lasts until
/// vblank, and `Queue::submit` needs the same lock, so no other thread can submit work meanwhile.
/// The instance is created with `DontWait`, and this waits on the same object with no wgpu lock held.
fn wait_for_frame_latency(surface: &wgpu::Surface<'_>, timeout: std::time::Duration) -> bool {
  #[cfg(windows)]
  {
    use windows::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject};

    if let Some(handle) = frame_latency_waitable(surface) {
      let timeout = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
      // SAFETY: `handle` is the swap chain's frame latency waitable object, a valid handle.
      return unsafe { WaitForSingleObject(handle, timeout) } == WAIT_OBJECT_0;
    }
    false
  }
  #[cfg(not(windows))]
  {
    let _ = (surface, timeout);
    false
  }
}

/// The swap chain's frame latency waitable object, on DX12.
///
/// The handle belongs to the swap chain, which lurq reconfigures only on the thread that draws with it, so it stays
/// open through a wait there.
#[cfg(windows)]
fn frame_latency_waitable(surface: &wgpu::Surface<'_>) -> Option<windows::Win32::Foundation::HANDLE> {
  // SAFETY: the HAL surface is only read.
  unsafe { surface.as_hal::<wgpu::hal::api::Dx12>() }.and_then(|hal| unsafe { hal.waitable_handle() })
}

struct WindowDisplayPair<'a> {
  window: WindowHandle<'a>,
  display: DisplayHandle<'a>,
}

impl raw_window_handle::HasWindowHandle for WindowDisplayPair<'_> {
  fn window_handle(&self) -> Result<WindowHandle<'_>, raw_window_handle::HandleError> {
    Ok(self.window)
  }
}

impl raw_window_handle::HasDisplayHandle for WindowDisplayPair<'_> {
  fn display_handle(&self) -> Result<DisplayHandle<'_>, raw_window_handle::HandleError> {
    Ok(self.display)
  }
}

impl Drop for WgpuRenderEngine {
  fn drop(&mut self) {
    let _own = app_errors::OwnWork::begin();
    self.release_gpu_resources();
  }
}

#[cfg(test)]
mod extension_tests {
  use super::{WgpuFrameExtension, WgpuRenderEngine};
  use crate::app::render_engine::RenderEngine;

  struct ContinuousExtension;

  impl WgpuFrameExtension for ContinuousExtension {
    fn wants_redraw(&self) -> bool {
      true
    }
  }

  #[test]
  fn frame_extension_can_drive_host_redraws() {
    let renderer = WgpuRenderEngine::new().with_frame_extension(ContinuousExtension);
    assert!(renderer.wants_redraw());
  }

  /// Writes down what it is told, in the order it is told it.
  struct Told(std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>);

  impl WgpuFrameExtension for Told {
    fn device_lost(&mut self) {
      self.0.lock().unwrap().push("device lost");
    }

    fn shutdown(&mut self) {
      self.0.lock().unwrap().push("shutdown");
    }
  }

  /// An engine with a device and an extension that was initialized with it, and what the extension is told.
  fn with_a_device() -> Option<(WgpuRenderEngine, std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>)> {
    let instance = super::new_instance(super::default_backends());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&super::device_descriptor(
      &adapter,
      wgpu::Features::empty(),
      &wgpu::Limits::default(),
    )))
    .ok()?;
    let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut engine = WgpuRenderEngine::new().with_frame_extension(Told(told.clone()));
    (engine.device, engine.queue) = (Some(device), Some(queue));
    engine.frame_extensions[0].initialized = true;
    Some((engine, told))
  }

  #[test]
  fn an_extension_is_told_once_that_its_device_is_lost_before_it_is_shut_down() {
    let Some((mut engine, told)) = with_a_device() else {
      eprintln!("skipped: no card to make a device on");
      return;
    };
    // The loss is found, as its card or wgpu says it.
    engine.lost.store(true, std::sync::atomic::Ordering::Release);
    assert!(engine.lost());
    engine.tell_extensions_of_loss();
    engine.tell_extensions_of_loss();
    assert_eq!(*told.lock().unwrap(), ["device lost"], "told once");
    drop(engine);
    assert_eq!(*told.lock().unwrap(), ["device lost", "shutdown"]);
  }

  #[test]
  fn an_extension_is_told_of_the_loss_by_an_engine_let_go_of_before_it_draws_again() {
    let Some((engine, told)) = with_a_device() else {
      eprintln!("skipped: no card to make a device on");
      return;
    };
    engine.lost.store(true, std::sync::atomic::Ordering::Release);
    // The tree lets go of a lost engine in the pass that finds it, with no frame between.
    drop(engine);
    assert_eq!(*told.lock().unwrap(), ["device lost", "shutdown"]);
  }

  #[test]
  fn an_extension_whose_device_lives_is_only_shut_down() {
    let Some((engine, told)) = with_a_device() else {
      eprintln!("skipped: no card to make a device on");
      return;
    };
    drop(engine);
    assert_eq!(*told.lock().unwrap(), ["shutdown"]);
  }

  #[test]
  fn an_extension_that_was_never_initialized_is_told_nothing() {
    let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let engine = WgpuRenderEngine::new().with_frame_extension(Told(told.clone()));
    engine.lost.store(true, std::sync::atomic::Ordering::Release);
    drop(engine);
    assert!(told.lock().unwrap().is_empty());
  }
}

impl RenderEngine for WgpuRenderEngine {
  #[cfg(target_os = "macos")]
  fn set_window_layer(&mut self, layer: &crate::app::window_layer::WindowLayer) {
    self.window_layer = Some(layer.clone());
  }

  #[cfg(target_os = "macos")]
  fn leave_present(&mut self) {
    self.resizing.leave_present = true;
  }

  #[cfg(target_os = "macos")]
  fn take_present(&mut self) -> Option<Box<dyn FnOnce() + Send>> {
    self.resizing.present.take()
  }

  // In a browser the engine holds the page canvas's surface in an `Rc` and is not `Send`: it draws where it is made,
  // as the trait's default says, and a browser has no render thread of lurq's.
  #[cfg(not(target_arch = "wasm32"))]
  fn take_send(&mut self) -> Option<Box<dyn RenderEngine + Send>> {
    Some(Box::new(std::mem::replace(self, Self::new())))
  }

  fn profile_backend(&self) -> &'static str {
    "wgpu"
  }
  #[cfg(feature = "perf_profile")]
  fn set_profile_context(&mut self, context: crate::app::profiler::ProfileContext) {
    self.profile_context = Some(context);
  }
  #[cfg(feature = "canvas")]
  fn prepare_canvases(&mut self, canvases: &[crate::canvas::CanvasHandle]) {
    self.canvases.clear();
    self
      .canvases
      .extend(canvases.iter().filter(|c| !c.status().software).cloned());
  }
  fn resize(&mut self, width: u32, height: u32) {
    self.width = width.max(1);
    self.height = height.max(1);
    self.clip_globals.clear();
    self.quad_clip_bind_groups.clear();
    self.glyph_clip_bind_groups.clear();
    #[cfg(feature = "raster")]
    self.image_clip_bind_groups.clear();
    // The surface is reconfigured by the next `render`, not here. Reconfiguring waits for the GPU and
    // recreates the swapchain, and a live resize can deliver hundreds of size events per frame (Windows
    // replays the ones queued during a modal sizing loop back to back), which stalled for seconds.
  }

  fn set_scale_factor(&mut self, scale_factor: f32) {
    self.scale_factor = scale_factor;
  }

  fn set_transparent(&mut self, transparent: bool) {
    self.transparent = transparent;
  }

  fn presents_alpha(&self) -> Option<bool> {
    use wgpu::CompositeAlphaMode::{Inherit, PostMultiplied, PreMultiplied};
    let config = self.surface_config.as_ref()?;
    Some(matches!(config.alpha_mode, PreMultiplied | PostMultiplied | Inherit))
  }

  fn draws_tooling(&mut self) {
    // The app's extensions are the app's windows': they are never initialized for this one.
    self.frame_extensions.clear();
  }

  fn render(&mut self, list: &RenderList, window: WindowHandle<'_>, display: DisplayHandle<'_>) -> bool {
    // An error of what is asked of wgpu from here is lurq's, but in the extensions' calls.
    let _own = app_errors::OwnWork::begin();
    // A device that is lost is asked nothing more: what it answers is errors.
    if self.device_is_lost() {
      self.tell_extensions_of_loss();
      #[cfg(feature = "screenshot")]
      if let Some(capture) = self.pending_frame_capture.take() {
        capture.target.fail("the graphics device was lost");
      }
      return false;
    }
    #[cfg(not(target_arch = "wasm32"))]
    self.look_for_the_card();
    let _total_start = profile_scope!();
    let _init_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _init_phase = self
      .profile_context
      .as_ref()
      .map(|context| context.phase(crate::app::profiler::Phase::RenderInit));
    self.ensure_initialized(window, display);
    // After a loss the card may give no device yet: the frame is not drawn, and is asked for again.
    if self.device.is_none() || self.surface.is_none() {
      #[cfg(feature = "screenshot")]
      if let Some(capture) = self.pending_frame_capture.take() {
        capture.target.fail("the graphics device was lost");
      }
      return false;
    }
    #[cfg(target_os = "macos")]
    let left_to_ui = {
      let left = self.resizing.leave_present;
      let Some(with_window) = self.show_with_the_window() else {
        #[cfg(feature = "screenshot")]
        if let Some(capture) = self.pending_frame_capture.take() {
          capture.target.fail("the window was given another size");
        }
        return false;
      };
      with_window && left
    };
    self.apply_pending_surface_size();
    let _init_dur = profile_elapsed!(_init_start);
    #[cfg(feature = "perf_profile")]
    drop(_init_phase);
    // Queries only while a session is active; otherwise this does no GPU work.
    #[cfg(feature = "perf_profile")]
    self
      .gpu_timer
      .begin_frame(self.device.as_ref().unwrap(), self.profile_context.as_ref());
    self.prepare_frame_extensions(list);
    // What the frame before this one no longer drew has been drawn by the card by now.
    #[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
    self.retired_card_frames.clear();
    #[cfg(feature = "perf_profile")]
    let mut _canvas_profile = crate::app::profile_types::CanvasProfile::default();
    #[cfg(feature = "canvas")]
    if !self.canvases.is_empty() || self.canvas_renderer.is_some() {
      let _canvas_start = profile_scope!();
      let device = self.device.as_ref().unwrap();
      let queue = self.queue.as_ref().unwrap();
      let renderer = self
        .canvas_renderer
        .get_or_insert_with(|| canvas::Renderer::new(device, queue).with_asset_budget(self.canvas_asset_budget));
      #[cfg(feature = "perf_profile")]
      {
        renderer.profile_context = self.profile_context.clone();
        renderer.gpu_marks = self.gpu_timer.canvas_marks();
      }
      renderer.process(device, queue, &self.canvases);
      #[cfg(feature = "perf_profile")]
      {
        self.gpu_timer.canvas_done(renderer.gpu_marks.take());
        _canvas_profile = renderer.profile;
        _canvas_profile.total = profile_elapsed!(_canvas_start);
      }
    }

    #[cfg(feature = "raster")]
    {
      // Resized and removed canvases release their old image IDs. Match DX12's
      // per-frame ownership so those backing textures cannot accumulate.
      let live_images: std::collections::HashSet<u64> = list.images.iter().map(|image| image.image_id).collect();
      self.image_texture_cache.retain(|id, _| live_images.contains(id));
      self
        .image_clip_bind_groups
        .retain(|key, _| live_images.contains(&key.image_id));
    }

    let frame_slot_waited = std::mem::take(&mut self.frame_slot_waited);
    let device = self.device.as_ref().unwrap();
    let queue = self.queue.as_ref().unwrap();
    let surface = self.surface.as_ref().unwrap();
    let config = self.surface_config.as_ref().unwrap();
    let vtx_buf = self.vertex_buffer.as_ref().unwrap();
    let idx_buf = self.index_buffer.as_ref().unwrap();

    let _acquire_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _acquire_phase = self
      .profile_context
      .as_ref()
      .map(|context| context.phase(crate::app::profiler::Phase::RenderAcquire));
    if !frame_slot_waited {
      wait_for_frame_latency(surface, FRAME_LATENCY_WAIT_TIMEOUT);
    }
    let output = match surface.get_current_texture() {
      wgpu::CurrentSurfaceTexture::Success(texture) | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
        FrameTarget::Surface(texture)
      }
      // The surface fell out of sync with the window — common on Vulkan during a
      // live resize (VK_ERROR_OUT_OF_DATE_KHR). Reconfigure to the current size
      // and retry once; without this the frame is skipped and the window stalls
      // (and stays stalled) while resizing.
      wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
        surface.configure(device, config);
        self.surface_configured();
        wait_for_frame_latency(surface, FRAME_LATENCY_WAIT_TIMEOUT);
        match surface.get_current_texture() {
          wgpu::CurrentSurfaceTexture::Success(texture) | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
            FrameTarget::Surface(texture)
          }
          _ => match self.offscreen_capture_target(device, config) {
            Some(target) => target,
            None => return false,
          },
        }
      }
      _ => match self.offscreen_capture_target(device, config) {
        Some(target) => target,
        None => {
          profile_if! {
            self.last_profile = RenderProfile {
              init: _init_dur,
              acquire: profile_elapsed!(_acquire_start),
              total: profile_elapsed!(_total_start),
              ..RenderProfile::default()
            };
          }
          return false;
        }
      },
    };
    let view = output.texture().create_view(&wgpu::TextureViewDescriptor {
      format: Some(render_target_format(config.format)),
      ..Default::default()
    });
    let _acquire_dur = profile_elapsed!(_acquire_start);
    #[cfg(feature = "perf_profile")]
    drop(_acquire_phase);

    let vw = config.width as f32;
    let vh = config.height as f32;
    let globals_buffer = self.globals_buffer.as_ref().unwrap();

    let globals = Globals::unclipped(vw, vh);
    let _globals_start = profile_scope!();
    let globals_bytes = bytemuck::bytes_of(&globals);
    if self.last_globals_bytes.as_slice() != globals_bytes {
      queue.write_buffer(globals_buffer, 0, globals_bytes);
      self.last_globals_bytes.clear();
      self.last_globals_bytes.extend_from_slice(globals_bytes);
    }
    let _globals_dur = profile_elapsed!(_globals_start);

    // Atlas — recreate texture only if size changed
    let _atlas_start = profile_scope!();
    let mut _atlas_upload_bytes = 0usize;
    let mut _atlas_upload_rects = 0usize;
    let mut _atlas_full_uploads = 0usize;
    let atlas = &list.atlas;
    let atlas_recreated = self.atlas_size != (atlas.width, atlas.height);
    if atlas_recreated {
      let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lurq_atlas"),
        size: wgpu::Extent3d {
          width: atlas.width,
          height: atlas.height,
          depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
      });
      let view = texture.create_view(&Default::default());
      let glyph_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lurq_glyph_bg"),
        layout: self.glyph_bgl.as_ref().unwrap(),
        entries: &[
          wgpu::BindGroupEntry {
            binding: 0,
            resource: globals_buffer.as_entire_binding(),
          },
          wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(&view),
          },
          wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::Sampler(self.atlas_sampler.as_ref().unwrap()),
          },
        ],
      });
      self.atlas_texture = Some(texture);
      self.atlas_view = Some(view);
      self.glyph_bind_group = Some(glyph_bind_group);
      self.glyph_clip_bind_groups.clear();
      self.atlas_size = (atlas.width, atlas.height);
    }
    if atlas_recreated || self.atlas_version != atlas.version {
      // The atlas is shared across windows; this engine's texture may be
      // several versions behind, so apply the log's rects newer than *our*
      // uploaded version — or the full atlas when the log no longer covers
      // the gap.
      let pending = if atlas_recreated {
        None
      } else {
        crate::app::glyph_engine::atlas_rects_to_apply(atlas, self.atlas_version)
      };
      let upload_full_atlas = pending.is_none();
      if upload_full_atlas {
        _atlas_upload_bytes = wgpu_staged_texture_bytes(atlas.width * 4, atlas.height);
        _atlas_upload_rects = 1;
        _atlas_full_uploads = 1;
        queue.write_texture(
          wgpu::TexelCopyTextureInfo {
            texture: self.atlas_texture.as_ref().unwrap(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
          },
          &atlas.data,
          wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(atlas.width * 4),
            rows_per_image: Some(atlas.height),
          },
          wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
          },
        );
      } else {
        for rect in pending.unwrap_or_default() {
          if rect.width == 0 || rect.height == 0 || rect.x >= atlas.width || rect.y >= atlas.height {
            continue;
          }
          let width = rect.width.min(atlas.width - rect.x);
          let height = rect.height.min(atlas.height - rect.y);
          let row_bytes = atlas.width as usize * 4;
          let rect_x_bytes = rect.x as usize * 4;
          let width_bytes = width as usize * 4;
          let start = rect.y as usize * row_bytes + rect_x_bytes;
          let end = start + (height as usize - 1) * row_bytes + width_bytes;
          if end > atlas.data.len() {
            continue;
          }
          _atlas_upload_bytes += wgpu_staged_texture_bytes(width * 4, height);
          _atlas_upload_rects += 1;
          queue.write_texture(
            wgpu::TexelCopyTextureInfo {
              texture: self.atlas_texture.as_ref().unwrap(),
              mip_level: 0,
              origin: wgpu::Origin3d {
                x: rect.x,
                y: rect.y,
                z: 0,
              },
              aspect: wgpu::TextureAspect::All,
            },
            &atlas.data[start..end],
            wgpu::TexelCopyBufferLayout {
              offset: 0,
              bytes_per_row: Some(atlas.width * 4),
              rows_per_image: Some(height),
            },
            wgpu::Extent3d {
              width,
              height,
              depth_or_array_layers: 1,
            },
          );
        }
      }
      self.atlas_version = atlas.version;
    }
    let _atlas_dur = profile_elapsed!(_atlas_start);

    let _encode_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _encode_phase = self
      .profile_context
      .as_ref()
      .map(|context| context.phase(crate::app::profiler::Phase::RenderEncode));
    let mut _buffer_upload_dur = Duration::default();
    let mut _image_texture_upload_dur = Duration::default();

    self.scratch_rect_instances.clear();
    self.scratch_rect_draws.clear();
    self.scratch_rect_draws.reserve(list.rects.len());
    self.scratch_gradient_data.clear();
    for r in &list.rects {
      let start = self.scratch_rect_instances.len();
      if let Some(shadow) = &r.shadow {
        self.scratch_rect_instances.push(QuadInstance::box_shadow(r, shadow));
        self.scratch_rect_draws.push(PreparedDraw { start, count: 1 });
        continue;
      }
      let gradient_offset = match &r.gradient {
        Some(gradient) => crate::layout::render_list::encode_gradient(&mut self.scratch_gradient_data, gradient),
        None => -1.0,
      };
      self.scratch_rect_instances.push(QuadInstance {
        pos: [r.x, r.y],
        size: [r.width, r.height],
        color: r.color.to_linear_f32_array(),
        radii_h: r.radii,
        radii_v: r.radii,
        stroke: [0.0; 4],
        pattern: [0.0; 4],
        transform: r.transform,
        xf_origin: r.transform_origin,
        shadow_sigma: 0.0,
        gradient_offset,
      });
      if r.stroke.iter().any(|s| *s > 0.0) {
        self.scratch_rect_instances.push(QuadInstance {
          pos: [r.x, r.y],
          size: [r.width, r.height],
          color: r.stroke_color.to_linear_f32_array(),
          radii_h: r.radii,
          radii_v: r.radii,
          stroke: r.stroke,
          // A stroke's pattern: its dash, its gap, and the edge its radii are at.
          pattern: [
            0.0,
            r.stroke_style.dash[0],
            r.stroke_style.dash[1],
            r.stroke_style.radii_at,
          ],
          transform: r.transform,
          xf_origin: r.transform_origin,
          shadow_sigma: 0.0,
          gradient_offset: crate::layout::render_list::encode_stroke_colors(
            &mut self.scratch_gradient_data,
            &r.stroke_style,
          ),
        });
      }
      self.scratch_rect_draws.push(PreparedDraw {
        start,
        count: self.scratch_rect_instances.len() - start,
      });
    }
    let _rect_upload_start = profile_scope!();
    let rect_instance_buf = self
      .rect_instance_buffer
      .write(device, queue, &self.scratch_rect_instances);
    _buffer_upload_dur += profile_elapsed!(_rect_upload_start);

    // Storage buffers must be non-empty; a single zeroed vec4 is enough when
    // no rect uses a gradient (their `gradient_offset` is -1 and the shader
    // never reads it).
    if self.scratch_gradient_data.is_empty() {
      self.scratch_gradient_data.push([0.0; 4]);
    }
    let gradient_bytes = bytemuck::cast_slice(&self.scratch_gradient_data);
    let gradients = self.gradients.as_mut().unwrap();
    let gradient_recreated = gradients.reserve(device, self.scratch_gradient_data.len());
    if gradient_recreated {
      let quad_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lurq_quad_bg"),
        layout: self.quad_bgl.as_ref().unwrap(),
        entries: &[
          wgpu::BindGroupEntry {
            binding: 0,
            resource: self.globals_buffer.as_ref().unwrap().as_entire_binding(),
          },
          wgpu::BindGroupEntry {
            binding: 1,
            resource: gradients.binding(),
          },
        ],
      });
      self.quad_bind_group = Some(quad_bind_group);
      self.quad_clip_bind_groups.clear();
    }
    let _gradient_upload_start = profile_scope!();
    if gradient_recreated || self.last_gradient_bytes.as_slice() != gradient_bytes {
      gradients.write(queue, &self.scratch_gradient_data);
      self.last_gradient_bytes.clear();
      self.last_gradient_bytes.extend_from_slice(gradient_bytes);
    }
    let gradients = self.gradients.as_ref().unwrap();
    _buffer_upload_dur += profile_elapsed!(_gradient_upload_start);

    self.scratch_glyph_instances.clear();
    self.scratch_glyph_instances.reserve(list.glyphs.len());
    let atlas_inverse = [
      1.0 / list.atlas.width.max(1) as f32,
      1.0 / list.atlas.height.max(1) as f32,
    ];
    self
      .scratch_glyph_instances
      .extend(list.glyphs.iter().map(|g| GlyphInstance {
        pos: [g.x, g.y],
        size: [g.width, g.height],
        color: g.color,
        uv_min: [g.atlas_min[0] * atlas_inverse[0], g.atlas_min[1] * atlas_inverse[1]],
        uv_max: [g.atlas_max[0] * atlas_inverse[0], g.atlas_max[1] * atlas_inverse[1]],
        transform: g.transform,
        xf_origin: g.transform_origin,
        sharpness: g.sharpness,
        color_glyph: if g.color_glyph { 1.0 } else { 0.0 },
        shadow_sigma: g.shadow_sigma,
      }));
    let _glyph_upload_start = profile_scope!();
    let glyph_instance_buf = self
      .glyph_instance_buffer
      .write(device, queue, &self.scratch_glyph_instances);
    _buffer_upload_dur += profile_elapsed!(_glyph_upload_start);

    #[cfg(feature = "raster")]
    let _image_upload_start = profile_scope!();
    // The frames that stay on the card: their surfaces are opened once, and the frame to draw is taken now, for
    // the part of its texture an image is drawn from is the frame's to say. A frame of another card is sent
    // from memory here, before anything is drawn.
    #[cfg(all(feature = "raster", windows))]
    if let (Some(image_bgl), Some(nv12_image_bgl), Some(image_sampler)) = (
      self.image_bgl.as_ref(),
      self.nv12_image_bgl.as_ref(),
      self.image_sampler.as_ref(),
    ) {
      let bind = |first: &wgpu::TextureView, second: Option<&wgpu::TextureView>| {
        let globals = wgpu::BindGroupEntry {
          binding: 0,
          resource: globals_buffer.as_entire_binding(),
        };
        let view = |binding, view| wgpu::BindGroupEntry {
          binding,
          resource: wgpu::BindingResource::TextureView(view),
        };
        let sampler = |binding| wgpu::BindGroupEntry {
          binding,
          resource: wgpu::BindingResource::Sampler(image_sampler),
        };
        match second {
          Some(second) => device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lurq_card_frame_planes_bg"),
            layout: nv12_image_bgl,
            entries: &[globals, view(1, first), view(2, second), sampler(3)],
          }),
          None => device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lurq_card_frame_bg"),
            layout: image_bgl,
            entries: &[globals, view(1, first), sampler(2)],
          }),
        }
      };
      for img in &list.images {
        let Some(frames) = card_frames::of(img) else {
          continue;
        };
        let kept = self
          .image_texture_cache
          .get(&img.image_id)
          .is_some_and(|cached| cached.is_compatible(img));
        if !kept {
          self.image_texture_cache.remove(&img.image_id);
          self.image_clip_bind_groups.clear();
          let size = (img.image_width, img.image_height);
          // Kept though nothing opens them: they are not asked for again in each frame.
          let opened =
            card_frames::Opened::open(device, &frames, size, &self.card_leases, &mut self.card_readers, &bind);
          self
            .image_texture_cache
            .insert(img.image_id, CachedImageTexture::Card(opened));
        }
        if let Some(CachedImageTexture::Card(opened)) = self.image_texture_cache.get_mut(&img.image_id) {
          opened.pick(queue);
        }
      }
    }

    // On Android the newest frame in a decoder's buffer is read into the image's texture, by work of the card's of its
    // own that is given to it before this frame's.
    #[cfg(all(feature = "raster", target_os = "android"))]
    if let (Some(image_bgl), Some(image_sampler)) = (self.image_bgl.as_ref(), self.image_sampler.as_ref()) {
      let bind = |view: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
          label: Some("lurq_hardware_buffer_frame_bg"),
          layout: image_bgl,
          entries: &[
            wgpu::BindGroupEntry {
              binding: 0,
              resource: globals_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
              binding: 1,
              resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
              binding: 2,
              resource: wgpu::BindingResource::Sampler(image_sampler),
            },
          ],
        })
      };
      let mut reads = None;
      for img in &list.images {
        let Some(frames) = hardware_buffers::of(img) else {
          continue;
        };
        let kept = self
          .image_texture_cache
          .get(&img.image_id)
          .is_some_and(|cached| cached.is_compatible(img));
        if !kept {
          let picture = hardware_buffers::Picture::new(&frames, (img.image_width, img.image_height), &self.card_leases);
          self
            .image_texture_cache
            .insert(img.image_id, CachedImageTexture::HardwareBuffers(picture));
          self.image_clip_bind_groups.clear();
        }
        if let Some(CachedImageTexture::HardwareBuffers(picture)) = self.image_texture_cache.get_mut(&img.image_id) {
          let reader = self
            .hardware_buffer_reader
            .get_or_insert_with(|| hardware_buffers::Reader::new(device));
          if picture.read(reader.as_mut(), &mut reads, bind) {
            self.image_clip_bind_groups.clear();
          }
        }
      }
      if let Some(reads) = reads {
        queue.submit(std::iter::once(reads.finish()));
      }
    }

    #[cfg(feature = "raster")]
    let image_instance_buf = {
      self.scratch_image_instances.clear();
      self.scratch_image_instances.reserve(list.images.len());
      let cache = &self.image_texture_cache;
      self.scratch_image_instances.extend(list.images.iter().map(|img| {
        let (uv_min, uv_max) = drawn_part(cache, img);
        let [matrix, full_range] = match cache.get(&img.image_id) {
          Some(CachedImageTexture::Nv12 { color, .. }) => *color,
          #[cfg(windows)]
          Some(CachedImageTexture::Card(opened)) => opened.colors().shader(),
          _ => [0.0, 0.0],
        };
        ImageInstance {
          pos: [img.x, img.y],
          size: [img.width, img.height],
          opacity: [img.opacity, canvas_image_flag(&img.native), matrix, full_range],
          transform: img.transform,
          xf_origin: img.transform_origin,
          uv_min,
          uv_max,
          radii: img.radii,
        }
      }));
      self
        .image_instance_buffer
        .write(device, queue, &self.scratch_image_instances)
    };
    #[cfg(feature = "raster")]
    {
      _buffer_upload_dur += profile_elapsed!(_image_upload_start);
    }

    // Draws in paint order, across the pipelines.
    self.scratch_ordered_draws.clear();
    self.scratch_ordered_draws.reserve(
      list.rects.len() + list.glyphs.len() + {
        #[cfg(feature = "raster")]
        {
          list.images.len()
        }
        #[cfg(not(feature = "raster"))]
        {
          0
        }
      },
    );
    for (index, rect) in list.rects.iter().enumerate() {
      self.scratch_ordered_draws.push((rect.order, OrderedDraw::Rect(index)));
    }
    glyph_runs(
      &list.glyphs,
      |clip| {
        scissor_rect(clip, vw, vh)
          .map(|(x, y, width, height)| [x as f32, y as f32, (x + width) as f32, (y + height) as f32])
      },
      |order, run| self.scratch_ordered_draws.push((order, OrderedDraw::Glyph(run))),
    );
    #[cfg(feature = "raster")]
    for (index, image) in list.images.iter().enumerate() {
      self
        .scratch_ordered_draws
        .push((image.order, OrderedDraw::Image(index)));
    }
    self.scratch_ordered_draws.sort_by_key(|(order, _)| *order);
    let ordered_draws = std::mem::take(&mut self.scratch_ordered_draws);

    // Faded subtrees paint into offscreen layers first, each before the
    // target it is composited into; the window's pass comes last. Without
    // layers the plan is the window's pass alone.
    // The light on a glass's rim falls to nothing over a logical pixel and a half, as the system's does.
    let glass_rim = (1.42 * self.scale_factor).max(1.0);
    let mut layer_plan = std::mem::take(&mut self.layer_plan);
    layer_plan.build(
      ordered_draws.len(),
      |index| ordered_draws[index].0,
      &list.layers,
      &list.backdrops,
    );
    self.scratch_layer_slots.clear();
    self.scratch_blur_slots.clear();
    self.scratch_backdrop_slots.clear();
    if layer_plan.has_layers() || layer_plan.has_backdrops() {
      let format = render_target_format(config.format);
      if self
        .layer_compositor
        .as_ref()
        .is_none_or(|compositor| compositor.format() != format)
      {
        self.layer_compositor = Some(layers::LayerCompositor::new(device, format));
      }
    }
    if let Some(compositor) = self.layer_compositor.as_mut() {
      compositor.begin_frame();
      // A backdrop blur reads the target its step is in. One whose kept
      // result is still the blur of what it reads takes that; the others run.
      // So does a blurred layer, which is not painted when its kept result
      // is still the blur of what it holds.
      let window = [config.width, config.height];
      backdrop_regions(list, &layer_plan, window, &mut self.scratch_backdrop_regions);
      let follows = group_backdrops(list, &layer_plan, &mut self.scratch_backdrop_regions);
      self.backdrop_inputs.describe(
        list,
        &layer_plan,
        ordered_draws.len(),
        |index| ordered_draws[index].1.painted(),
        &self.scratch_backdrop_regions,
        window,
      );
      self.layer_blur_inputs.describe(
        list,
        &layer_plan,
        ordered_draws.len(),
        |index| ordered_draws[index].1.painted(),
        &self.scratch_backdrop_regions,
        window,
      );
      compositor.acquire_layers(
        device,
        list,
        &layer_plan,
        &self.layer_blur_inputs,
        window,
        &mut self.scratch_layer_slots,
        &mut self.scratch_blur_slots,
      );
      // A blur that follows another's is put back from the leader's, and has no texture of its own.
      let led: Vec<Option<BackdropRegion>> = self
        .scratch_backdrop_regions
        .iter()
        .zip(&follows)
        .map(|(region, leader)| region.filter(|_| leader.is_none()))
        .collect();
      compositor.acquire_backdrops(
        device,
        &led,
        &self.backdrop_inputs,
        window,
        &mut self.scratch_backdrop_slots,
      );
      let mut followers = 0;
      for (index, lead) in follows.iter().enumerate() {
        if let (Some(lead), Some(region)) = (lead, self.scratch_backdrop_regions[index]) {
          let followed = self.scratch_backdrop_slots[*lead].map(|slots| slots.followed_by(region, followers));
          followers += 1;
          self.scratch_backdrop_slots[index] = followed;
        }
      }
    }

    // A frame that is read back, by a backdrop blur of the window or a capture, is painted beside a surface
    // whose texture cannot be copied from, and put onto it in a last pass; see `surface_proxy`.
    let mut frame_is_read = false;
    if !self.surface_copies {
      frame_is_read = layer_plan
        .targets()
        .iter()
        .filter(|target| target.layer.is_none())
        .flat_map(|target| layer_plan.steps(target))
        .any(|step| {
          matches!(step, LayerStep::Backdrop(index)
            if self.scratch_backdrop_slots.get(*index).copied().flatten().is_some_and(|slots| slots.runs()))
        });
      #[cfg(feature = "screenshot")]
      {
        frame_is_read |= self.pending_frame_capture.is_some();
      }
    }
    if frame_is_read {
      let format = render_target_format(config.format);
      if !self
        .surface_proxy
        .as_ref()
        .is_some_and(|proxy| proxy.fits(format, config.width, config.height))
      {
        self.surface_proxy = Some(surface_proxy::SurfaceProxy::new(
          device,
          format,
          config.width,
          config.height,
        ));
      }
    }
    let surface_proxy = self.surface_proxy.as_ref().filter(|_| frame_is_read);
    let (window_texture, window_view) = match surface_proxy {
      Some(proxy) => (proxy.texture(), proxy.view()),
      None => (output.texture(), &view),
    };

    let mut encoder = device.create_command_encoder(&Default::default());
    #[cfg(feature = "perf_profile")]
    let target_count = layer_plan.targets().len();
    #[cfg(feature = "perf_profile")]
    let mut _draw_calls = 0usize;
    #[cfg(feature = "perf_profile")]
    let mut _layers = crate::app::profile_types::LayerProfile::default();
    for (target_index, target) in layer_plan.targets().iter().enumerate() {
      let layer_slot = self.scratch_layer_slots.get(target_index).copied().flatten();
      // A blurred layer put back from its kept blur, and what it holds, are not painted.
      if target.layer.is_some() && layer_slot.is_none() {
        continue;
      }
      let (space, target_view, clear) = match (target.layer, layer_slot, self.layer_compositor.as_ref()) {
        (Some(layer), Some(slot), Some(compositor)) => (
          compositor.space(slot, &list.layers[layer]),
          compositor.view(slot).clone(),
          wgpu::Color::TRANSPARENT,
        ),
        _ => (
          TargetSpace::window(vw, vh),
          window_view.clone(),
          wgpu_clear_color(list.clear_color),
        ),
      };
      // A backdrop blur that runs ends the target's pass, reads what it
      // painted and starts another that keeps it, so a target is painted in
      // one pass more than it has backdrop blurs that run.
      #[cfg_attr(
        not(feature = "perf_profile"),
        allow(unused_variables, unused_assignments, unused_mut)
      )]
      let mut backdrops_left = layer_plan
        .steps(target)
        .iter()
        .filter(|step| {
          matches!(step, LayerStep::Backdrop(index)
            if self.scratch_backdrop_slots.get(*index).copied().flatten().is_some_and(|slots| slots.runs()))
        })
        .count();
      macro_rules! begin_target_pass {
        ($load:expr, $first:expr) => {
          encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(if target.layer.is_some() {
              "lurq_layer_pass"
            } else {
              "lurq_pass"
            }),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
              view: &target_view,
              depth_slice: None,
              resolve_target: None,
              ops: wgpu::Operations {
                load: $load,
                store: wgpu::StoreOp::Store,
              },
            })],
            // The UI's GPU time: the first pass's start to the end of the
            // window's last pass.
            #[cfg(feature = "perf_profile")]
            timestamp_writes: self.gpu_timer.ui_pass_writes(
              $first && target_index == 0,
              target_index + 1 == target_count && backdrops_left == 0,
            ),
            ..Default::default()
          })
        };
      }
      let mut pass = begin_target_pass!(wgpu::LoadOp::Clear(clear), true);
      profile_if! { _layers.render_passes += 1; }

      let mut active_pipeline = None;
      let mut active_vertex_buffer = None;
      let mut active_index_buffer = None;

      // A layer is painted into a texture of its own and composited where it shows: only the window's own
      // draws are left out under a cover.
      let covered = target
        .layer
        .is_none()
        .then(|| {
          covered::Covered::of(layer_plan.steps(target), |draw| {
            matches!(ordered_draws[draw].1, OrderedDraw::Rect(index)
              if covered::covers(&list.rects[index], space.width, space.height))
          })
        })
        .flatten();
      for (step_index, step) in layer_plan.steps(target).iter().enumerate() {
        let range = match step {
          LayerStep::Draws(range) => range.clone(),
          LayerStep::Backdrop(index) => {
            let (Some(backdrop), Some(compositor)) = (
              self.scratch_backdrop_slots.get(*index).copied().flatten(),
              self.layer_compositor.as_ref(),
            ) else {
              continue;
            };
            if backdrop.runs() {
              let (target_texture, target_origin) = match (target.layer, layer_slot) {
                (Some(layer), Some(slot)) => (compositor.texture(slot), list.layers[layer].painted().0),
                _ => (window_texture, [0, 0]),
              };
              drop(pass);
              let _blur_passes = compositor.prepare_backdrop(
                queue,
                &mut encoder,
                vtx_buf,
                idx_buf,
                target_texture,
                target_origin,
                &backdrop,
              );
              backdrops_left -= 1;
              pass = begin_target_pass!(wgpu::LoadOp::Load, false);
              profile_if! {
                _layers.render_passes += _blur_passes + 1;
                _layers.blur_draws += _blur_passes;
                _layers.target_copies += 1;
                _layers.backdrops_blurred += 1;
              }
              // A new pass starts with nothing bound.
              active_vertex_buffer = None;
              active_index_buffer = None;
            } else {
              // Its kept result is put back in the pass, as it is.
              profile_if! { _layers.backdrops_reused += 1; }
            }
            if active_vertex_buffer != Some(ActiveVertexBuffer::CommonQuad) {
              pass.set_vertex_buffer(0, vtx_buf.slice(..));
              active_vertex_buffer = Some(ActiveVertexBuffer::CommonQuad);
            }
            if active_index_buffer != Some(ActiveIndexBuffer::CommonU16) {
              pass.set_index_buffer(idx_buf.slice(..), wgpu::IndexFormat::Uint16);
              active_index_buffer = Some(ActiveIndexBuffer::CommonU16);
            }
            active_pipeline = Some(ActivePipeline::Layer);
            if set_scissor(&mut pass, space.layer_rect(backdrop.bounds()), &space) {
              let glass = list.backdrops[*index]
                .glass
                .and_then(|glass| list.glasses.get(glass as usize));
              compositor.composite_backdrop(device, queue, &mut pass, &backdrop, &space, glass, glass_rim);
              profile_if! {
                _draw_calls += 2;
                _layers.blur_draws += 2;
              }
            }
            continue;
          }
          LayerStep::Composite(child) => {
            if covered.is_some_and(|covered| covered.hides_step(step_index)) {
              continue;
            }
            let child_layer = layer_plan.targets()[*child].layer;
            let child_slot = self.scratch_layer_slots.get(*child).copied().flatten();
            let child_blur = self.scratch_blur_slots.get(*child).copied().flatten();
            let (Some(layer), Some(compositor)) = (child_layer, self.layer_compositor.as_ref()) else {
              continue;
            };
            // A blurred layer needs its blur, painted now or kept; another its own texture.
            if child_blur.is_none() && child_slot.is_none() {
              continue;
            }
            let layer = &list.layers[layer];
            if !set_scissor(&mut pass, space.layer_rect(layer.bounds), &space) {
              continue;
            }
            if active_vertex_buffer != Some(ActiveVertexBuffer::CommonQuad) {
              pass.set_vertex_buffer(0, vtx_buf.slice(..));
              active_vertex_buffer = Some(ActiveVertexBuffer::CommonQuad);
            }
            if active_index_buffer != Some(ActiveIndexBuffer::CommonU16) {
              pass.set_index_buffer(idx_buf.slice(..), wgpu::IndexFormat::Uint16);
              active_index_buffer = Some(ActiveIndexBuffer::CommonU16);
            }
            match (child_blur, child_slot) {
              (Some(blur_slots), _) => {
                compositor.composite_blurred(queue, &mut pass, &blur_slots, layer, &space);
                profile_if! { _layers.blur_draws += 1; }
              }
              (None, Some(slot)) => compositor.composite(queue, &mut pass, slot, layer, &space),
              (None, None) => {}
            }
            profile_if! { _draw_calls += 1; }
            active_pipeline = Some(ActivePipeline::Layer);
            continue;
          }
        };
        let first_draw = range.start;
        let draws = &ordered_draws[range];
        let mut next_draw = 0;
        while let Some((_, draw)) = draws.get(next_draw) {
          next_draw += 1;
          if covered.is_some_and(|covered| covered.hides_draw(step_index, first_draw + next_draw - 1)) {
            continue;
          }
          match draw {
            OrderedDraw::Rect(index) => {
              let r = &list.rects[*index];
              if covered::paints_nothing(r) {
                continue;
              }
              if !set_scissor(&mut pass, space.clip(r.clip), &space) {
                continue;
              }
              let prepared = &self.scratch_rect_draws[*index];
              let start = (prepared.start * std::mem::size_of::<QuadInstance>()) as wgpu::BufferAddress;
              let end =
                ((prepared.start + prepared.count) * std::mem::size_of::<QuadInstance>()) as wgpu::BufferAddress;
              if active_pipeline != Some(ActivePipeline::Quad) {
                pass.set_pipeline(self.quad_pipeline.as_ref().unwrap());
                active_pipeline = Some(ActivePipeline::Quad);
              }
              if needs_clip_globals(r.clip, &space) {
                let (clip_key, clip_globals) = self.clip_globals.get(device, queue, r.clip, &space);
                let clip_bind_group = self.quad_clip_bind_groups.entry(clip_key).or_insert_with(|| {
                  device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("lurq_quad_clip_bg"),
                    layout: self.quad_bgl.as_ref().unwrap(),
                    entries: &[
                      wgpu::BindGroupEntry {
                        binding: 0,
                        resource: clip_globals.as_entire_binding(),
                      },
                      wgpu::BindGroupEntry {
                        binding: 1,
                        resource: gradients.binding(),
                      },
                    ],
                  })
                });
                pass.set_bind_group(0, &*clip_bind_group, &[]);
              } else {
                pass.set_bind_group(0, self.quad_bind_group.as_ref().unwrap(), &[]);
              }
              if active_vertex_buffer != Some(ActiveVertexBuffer::CommonQuad) {
                pass.set_vertex_buffer(0, vtx_buf.slice(..));
                active_vertex_buffer = Some(ActiveVertexBuffer::CommonQuad);
              }
              pass.set_vertex_buffer(1, rect_instance_buf.unwrap().slice(start..end));
              if active_index_buffer != Some(ActiveIndexBuffer::CommonU16) {
                pass.set_index_buffer(idx_buf.slice(..), wgpu::IndexFormat::Uint16);
                active_index_buffer = Some(ActiveIndexBuffer::CommonU16);
              }
              pass.draw_indexed(0..6, 0, 0..prepared.count as u32);
              profile_if! { _draw_calls += 1; }
            }
            OrderedDraw::Glyph(run) => {
              // The texts painted next join this draw: those under its clip,
              // or any that no clip cuts when none cuts this one.
              let following = draws[next_draw..].iter().map(|(_, draw)| draw.glyph_run());
              let batch = batch_glyph_runs(&list.glyphs, *run, following, space.is_window());
              next_draw += batch.joined;
              let (start, count) = (run.start, batch.count);
              let glyph_slice = &list.glyphs[start..start + count];
              let clip = if batch.unclipped {
                crate::layout::quad::ClipRect::default()
              } else {
                glyph_slice[0].clip
              };
              if glyph_slice.is_empty() || !set_scissor(&mut pass, space.clip(clip), &space) {
                continue;
              }
              let start_byte = (start * std::mem::size_of::<GlyphInstance>()) as wgpu::BufferAddress;
              let end_byte = ((start + count) * std::mem::size_of::<GlyphInstance>()) as wgpu::BufferAddress;
              if active_pipeline != Some(ActivePipeline::Glyph) {
                pass.set_pipeline(self.glyph_pipeline.as_ref().unwrap());
                active_pipeline = Some(ActivePipeline::Glyph);
              }
              if needs_clip_globals(clip, &space) {
                let (clip_key, clip_globals) = self.clip_globals.get(device, queue, clip, &space);
                let clip_bind_group = self.glyph_clip_bind_groups.entry(clip_key).or_insert_with(|| {
                  device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("lurq_glyph_clip_bg"),
                    layout: self.glyph_bgl.as_ref().unwrap(),
                    entries: &[
                      wgpu::BindGroupEntry {
                        binding: 0,
                        resource: clip_globals.as_entire_binding(),
                      },
                      wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(self.atlas_view.as_ref().unwrap()),
                      },
                      wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(self.atlas_sampler.as_ref().unwrap()),
                      },
                    ],
                  })
                });
                pass.set_bind_group(0, &*clip_bind_group, &[]);
              } else {
                pass.set_bind_group(0, self.glyph_bind_group.as_ref().unwrap(), &[]);
              }
              if active_vertex_buffer != Some(ActiveVertexBuffer::CommonQuad) {
                pass.set_vertex_buffer(0, vtx_buf.slice(..));
                active_vertex_buffer = Some(ActiveVertexBuffer::CommonQuad);
              }
              pass.set_vertex_buffer(1, glyph_instance_buf.unwrap().slice(start_byte..end_byte));
              if active_index_buffer != Some(ActiveIndexBuffer::CommonU16) {
                pass.set_index_buffer(idx_buf.slice(..), wgpu::IndexFormat::Uint16);
                active_index_buffer = Some(ActiveIndexBuffer::CommonU16);
              }
              pass.draw_indexed(0..6, 0, 0..count as u32);
              profile_if! { _draw_calls += 1; }
            }
            #[cfg(feature = "raster")]
            OrderedDraw::Image(index) => {
              let img = &list.images[*index];
              let image_bgl = self.image_bgl.as_ref().unwrap().clone();
              let nv12_image_bgl = self.nv12_image_bgl.as_ref().unwrap().clone();
              let image_sampler = self.image_sampler.as_ref().unwrap().clone();
              let image_pipeline = self.image_pipeline.as_ref().unwrap().clone();
              let nv12_image_pipeline = self.nv12_image_pipeline.as_ref().unwrap().clone();
              let i420_image_bgl = self.i420_image_bgl.as_ref().unwrap().clone();
              let i420_image_pipeline = self.i420_image_pipeline.as_ref().unwrap().clone();

              let external_wgpu_image = img
                .native
                .as_ref()
                .filter(|native| native.backend() == crate::images::NativeImageBackend::WgpuExternalRgba);
              #[cfg(feature = "canvas")]
              let canvas_image = img
                .native
                .as_ref()
                .filter(|n| n.backend() == crate::images::NativeImageBackend::Canvas);
              #[cfg(not(feature = "canvas"))]
              let canvas_image: Option<&crate::images::NativeImageData> = None;
              #[cfg(feature = "canvas")]
              if let Some(native) = canvas_image {
                let snapshot = native
                  .payload::<crate::canvas::CanvasWeak>()
                  .and_then(|c| c.upgrade())
                  .and_then(|c| self.canvas_renderer.as_ref()?.snapshot(&c));
                let Some(snapshot) = snapshot else {
                  continue;
                };
                let current = self.image_texture_cache.get(&img.image_id).is_some_and(
                  |c| matches!(c,CachedImageTexture::ExternalRgba {version,..} if *version==snapshot.version),
                );
                if !current {
                  let Some(made) = create_external_rgba_cached_image_texture(
                    device,
                    &image_bgl,
                    &image_sampler,
                    globals_buffer,
                    snapshot,
                  ) else {
                    continue;
                  };
                  self.image_texture_cache.insert(img.image_id, made);
                  self.image_clip_bind_groups.clear();
                }
              }
              if let Some(native) = external_wgpu_image {
                let slot = native.payload::<crate::images::WgpuExternalImageState>();
                let Some(snapshot) = slot.and_then(crate::images::WgpuExternalImageState::snapshot) else {
                  self.image_texture_cache.remove(&img.image_id);
                  continue;
                };
                // A view the app gave before a loss is of the lost device, and of the instance of wgpu that
                // went with it: nothing is asked of wgpu with it, and nothing is drawn of it until the app
                // gives one of this device.
                if !snapshot.is_of(self.device_number) {
                  self.image_texture_cache.remove(&img.image_id);
                  continue;
                }
                let is_current = self.image_texture_cache.get(&img.image_id).is_some_and(|cached| {
                  matches!(
                    cached,
                    CachedImageTexture::ExternalRgba {
                      width,
                      height,
                      version,
                      ..
                    } if *width == snapshot.width && *height == snapshot.height && *version == snapshot.version
                  )
                });
                if !is_current {
                  // And one of another device all the same, given late by something of the app that was not
                  // told of the loss, is refused by this device, which ends nothing.
                  let Some(made) = create_external_rgba_cached_image_texture(
                    device,
                    &image_bgl,
                    &image_sampler,
                    globals_buffer,
                    snapshot,
                  ) else {
                    self.image_texture_cache.remove(&img.image_id);
                    continue;
                  };
                  self.image_texture_cache.insert(img.image_id, made);
                  self.image_clip_bind_groups.clear();
                  // Its view is this device's to let go of, should the device be lost.
                  if let Some(slot) = slot {
                    self.external_slots.retain(|known| known.upgrade().is_some());
                    if !self.external_slots.iter().any(|known| known.is(slot)) {
                      self.external_slots.push(slot.downgrade());
                    }
                  }
                }
              } else if canvas_image.is_none()
                && !self
                  .image_texture_cache
                  .get(&img.image_id)
                  .is_some_and(|cached| cached.is_compatible(img))
              {
                self.image_texture_cache.remove(&img.image_id);
                self.image_clip_bind_groups.clear();
              }
              // A frame of a video that stays on the card is another buffer with each frame: its textures are
              // made anew of the one shown now. Those of the frame before are kept until the next frame is
              // drawn, which the card may still be drawing them for.
              #[cfg(any(target_os = "macos", target_os = "ios"))]
              if self
                .image_texture_cache
                .get(&img.image_id)
                .is_some_and(|cached| cached.is_another_frame_of_the_card(img))
                && let Some(before) = self.image_texture_cache.remove(&img.image_id)
              {
                self.retired_card_frames.push(before);
                self.image_clip_bind_groups.clear();
              }

              if external_wgpu_image.is_none()
                && canvas_image.is_none()
                && !is_card_frames(img)
                && !self.image_texture_cache.contains_key(&img.image_id)
              {
                let _image_texture_upload_start = profile_scope!();
                let cached = match img.image_format {
                  crate::images::ImagePixelFormat::Rgba8 => Some(create_rgba_cached_image_texture(
                    device,
                    queue,
                    &image_bgl,
                    &image_sampler,
                    globals_buffer,
                    img,
                  )),
                  crate::images::ImagePixelFormat::I420 => create_i420_cached_image_texture(
                    device,
                    queue,
                    &i420_image_bgl,
                    &image_sampler,
                    globals_buffer,
                    img,
                  ),
                  crate::images::ImagePixelFormat::Nv12 => create_nv12_cached_image_texture(
                    device,
                    queue,
                    &nv12_image_bgl,
                    &image_bgl,
                    &image_sampler,
                    globals_buffer,
                    img,
                  ),
                };
                _image_texture_upload_dur += profile_elapsed!(_image_texture_upload_start);
                let Some(cached) = cached else {
                  continue;
                };
                self.image_texture_cache.insert(img.image_id, cached);
                self.image_clip_bind_groups.clear();
              }

              let Some(cached) = self.image_texture_cache.get_mut(&img.image_id) else {
                continue;
              };
              match cached {
                CachedImageTexture::ExternalRgba { .. } => {}
                #[cfg(any(target_os = "macos", target_os = "ios"))]
                CachedImageTexture::CvRgba { .. } => {}
                CachedImageTexture::Rgba {
                  texture,
                  animation_frames,
                  frame_index,
                  version,
                  ..
                } => {
                  if animation_frames.is_some() {
                    *frame_index = img.frame_index;
                    *version = img.version;
                  } else if *frame_index != img.frame_index || *version != img.version {
                    let _image_texture_upload_start = profile_scope!();
                    write_rgba_image_texture(queue, texture, img);
                    _image_texture_upload_dur += profile_elapsed!(_image_texture_upload_start);
                    *frame_index = img.frame_index;
                    *version = img.version;
                  }
                }
                CachedImageTexture::Nv12 {
                  y_texture,
                  uv_texture,
                  frame_index,
                  version,
                  ..
                } => {
                  if img.native.is_none() && (*frame_index != img.frame_index || *version != img.version) {
                    let _image_texture_upload_start = profile_scope!();
                    if !write_nv12_image_textures(queue, y_texture, uv_texture, img) {
                      _image_texture_upload_dur += profile_elapsed!(_image_texture_upload_start);
                      continue;
                    }
                    _image_texture_upload_dur += profile_elapsed!(_image_texture_upload_start);
                    *frame_index = img.frame_index;
                    *version = img.version;
                  }
                }
                CachedImageTexture::I420 {
                  textures,
                  frame_index,
                  version,
                  ..
                } => {
                  if *frame_index != img.frame_index || *version != img.version {
                    let _image_texture_upload_start = profile_scope!();
                    if !write_i420_image_textures(queue, textures, img) {
                      _image_texture_upload_dur += profile_elapsed!(_image_texture_upload_start);
                      continue;
                    }
                    _image_texture_upload_dur += profile_elapsed!(_image_texture_upload_start);
                    *frame_index = img.frame_index;
                    *version = img.version;
                  }
                }
                // Nothing is sent to the card for a frame that is there already.
                #[cfg(windows)]
                CachedImageTexture::Card(_) => {}
                #[cfg(target_os = "android")]
                CachedImageTexture::HardwareBuffers(_) => {}
              }

              if !set_scissor(&mut pass, space.clip(img.clip), &space) {
                continue;
              }

              // A card's frame of red, green and blue is drawn as a texture the app gave is: one view, bound.
              #[cfg(windows)]
              let card_rgba = match &*cached {
                CachedImageTexture::Card(opened) if opened.is_rgba() => match opened.drawn() {
                  Some((surface, slot)) => Some((&slot.bind_group, &slot.first, surface)),
                  None => continue,
                },
                _ => None,
              };
              #[cfg(not(windows))]
              let card_rgba: Option<(&wgpu::BindGroup, &wgpu::TextureView, usize)> = None;
              let one_view = match (&*cached, card_rgba) {
                (_, Some(found)) => Some(found),
                (CachedImageTexture::ExternalRgba { bind_group, view, .. }, None) => Some((bind_group, view, 0)),
                #[cfg(any(target_os = "macos", target_os = "ios"))]
                (CachedImageTexture::CvRgba { bind_group, view, .. }, None) => Some((bind_group, view, 0)),
                #[cfg(target_os = "android")]
                (CachedImageTexture::HardwareBuffers(picture), None) => match picture.drawn() {
                  Some((bind_group, view)) => Some((bind_group, view, 0)),
                  None => continue,
                },
                _ => None,
              };

              match &*cached {
                _ if one_view.is_some() => {
                  let (bind_group, view, frame) = one_view.expect("just found");
                  if active_pipeline != Some(ActivePipeline::Image) {
                    pass.set_pipeline(&image_pipeline);
                    active_pipeline = Some(ActivePipeline::Image);
                  }
                  if needs_clip_globals(img.clip, &space) {
                    let (clip_key, clip_globals) = self.clip_globals.get(device, queue, img.clip, &space);
                    let bind_key = ImageClipBindGroupKey {
                      image_id: img.image_id,
                      frame_index: frame,
                      clip: clip_key,
                      format: ImageClipFormat::Rgba,
                    };
                    let clip_bind_group = self.image_clip_bind_groups.entry(bind_key).or_insert_with(|| {
                      device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("lurq_external_image_clip_bg"),
                        layout: &image_bgl,
                        entries: &[
                          wgpu::BindGroupEntry {
                            binding: 0,
                            resource: clip_globals.as_entire_binding(),
                          },
                          wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(view),
                          },
                          wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&image_sampler),
                          },
                        ],
                      })
                    });
                    pass.set_bind_group(0, &*clip_bind_group, &[]);
                  } else {
                    pass.set_bind_group(0, &*bind_group, &[]);
                  }
                }
                CachedImageTexture::Rgba {
                  bind_group,
                  view,
                  animation_frames,
                  ..
                } => {
                  let (bind_group, view) = animation_frames
                    .as_ref()
                    .and_then(|frames| frames.get(img.frame_index))
                    .map(|frame| (&frame.bind_group, &frame.view))
                    .unwrap_or((bind_group, view));
                  if active_pipeline != Some(ActivePipeline::Image) {
                    pass.set_pipeline(&image_pipeline);
                    active_pipeline = Some(ActivePipeline::Image);
                  }
                  if needs_clip_globals(img.clip, &space) {
                    let (clip_key, clip_globals) = self.clip_globals.get(device, queue, img.clip, &space);
                    let bind_key = ImageClipBindGroupKey {
                      image_id: img.image_id,
                      frame_index: img.frame_index,
                      clip: clip_key,
                      format: ImageClipFormat::Rgba,
                    };
                    let clip_bind_group = self.image_clip_bind_groups.entry(bind_key).or_insert_with(|| {
                      device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("lurq_image_clip_bg"),
                        layout: &image_bgl,
                        entries: &[
                          wgpu::BindGroupEntry {
                            binding: 0,
                            resource: clip_globals.as_entire_binding(),
                          },
                          wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(view),
                          },
                          wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&image_sampler),
                          },
                        ],
                      })
                    });
                    pass.set_bind_group(0, &*clip_bind_group, &[]);
                  } else {
                    pass.set_bind_group(0, bind_group, &[]);
                  }
                }
                CachedImageTexture::I420 {
                  bind_group,
                  y_view,
                  u_view,
                  v_view,
                  ..
                } => {
                  if active_pipeline != Some(ActivePipeline::I420Image) {
                    pass.set_pipeline(&i420_image_pipeline);
                    active_pipeline = Some(ActivePipeline::I420Image);
                  }
                  if needs_clip_globals(img.clip, &space) {
                    let (clip_key, clip_globals) = self.clip_globals.get(device, queue, img.clip, &space);
                    let bind_key = ImageClipBindGroupKey {
                      image_id: img.image_id,
                      frame_index: img.frame_index,
                      clip: clip_key,
                      format: ImageClipFormat::I420,
                    };
                    let clip_bind_group = self.image_clip_bind_groups.entry(bind_key).or_insert_with(|| {
                      i420_bind_group(
                        device,
                        &i420_image_bgl,
                        clip_globals,
                        [y_view, u_view, v_view],
                        &image_sampler,
                      )
                    });
                    pass.set_bind_group(0, &*clip_bind_group, &[]);
                  } else {
                    pass.set_bind_group(0, bind_group, &[]);
                  }
                }
                nv12 => {
                  // The two planes to draw, and which frame they are: of memory's one texture, or of the card's
                  // texture that is shown now.
                  let (bind_group, y_view, uv_view, frame) = match nv12 {
                    CachedImageTexture::Nv12 {
                      bind_group,
                      y_view,
                      uv_view,
                      ..
                    } => (&*bind_group, &*y_view, &*uv_view, img.frame_index),
                    #[cfg(windows)]
                    CachedImageTexture::Card(opened) => {
                      let Some((surface, slot)) = opened.drawn() else {
                        continue;
                      };
                      let Some(color) = slot.second.as_ref() else {
                        continue;
                      };
                      (&slot.bind_group, &slot.first, color, surface)
                    }
                    _ => continue,
                  };
                  if active_pipeline != Some(ActivePipeline::Nv12Image) {
                    pass.set_pipeline(&nv12_image_pipeline);
                    active_pipeline = Some(ActivePipeline::Nv12Image);
                  }
                  if needs_clip_globals(img.clip, &space) {
                    let (clip_key, clip_globals) = self.clip_globals.get(device, queue, img.clip, &space);
                    let bind_key = ImageClipBindGroupKey {
                      image_id: img.image_id,
                      frame_index: frame,
                      clip: clip_key,
                      format: ImageClipFormat::Nv12,
                    };
                    let clip_bind_group = self.image_clip_bind_groups.entry(bind_key).or_insert_with(|| {
                      device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("lurq_nv12_image_clip_bg"),
                        layout: &nv12_image_bgl,
                        entries: &[
                          wgpu::BindGroupEntry {
                            binding: 0,
                            resource: clip_globals.as_entire_binding(),
                          },
                          wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(y_view),
                          },
                          wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(uv_view),
                          },
                          wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&image_sampler),
                          },
                        ],
                      })
                    });
                    pass.set_bind_group(0, &*clip_bind_group, &[]);
                  } else {
                    pass.set_bind_group(0, &*bind_group, &[]);
                  }
                }
              }
              let image_instance_stride = std::mem::size_of::<ImageInstance>() as wgpu::BufferAddress;
              let image_instance_start = *index as wgpu::BufferAddress * image_instance_stride;
              let image_instance_end = image_instance_start + image_instance_stride;
              if active_vertex_buffer != Some(ActiveVertexBuffer::CommonQuad) {
                pass.set_vertex_buffer(0, vtx_buf.slice(..));
                active_vertex_buffer = Some(ActiveVertexBuffer::CommonQuad);
              }
              pass.set_vertex_buffer(
                1,
                image_instance_buf
                  .unwrap()
                  .slice(image_instance_start..image_instance_end),
              );
              if active_index_buffer != Some(ActiveIndexBuffer::CommonU16) {
                pass.set_index_buffer(idx_buf.slice(..), wgpu::IndexFormat::Uint16);
                active_index_buffer = Some(ActiveIndexBuffer::CommonU16);
              }
              pass.draw_indexed(0..6, 0, 0..1);
              profile_if! { _draw_calls += 1; }
            }
          }
        }
      }
      drop(pass);
      // A blurred layer is reduced and blurred along x once it is painted;
      // the pass compositing it blurs along y.
      if let (Some(slot), Some(blur_slots), Some(compositor)) = (
        layer_slot,
        self.scratch_blur_slots.get(target_index).copied().flatten(),
        self.layer_compositor.as_ref(),
      ) {
        let _blur_passes = compositor.prepare_blur(queue, &mut encoder, vtx_buf, idx_buf, slot, &blur_slots);
        profile_if! {
          _layers.render_passes += _blur_passes;
          _layers.blur_draws += _blur_passes;
        }
      }
    }
    if let Some(compositor) = self.layer_compositor.as_mut() {
      compositor.end_frame();
      profile_if! {
        (_layers.textures, _layers.texture_bytes) = compositor.texture_stats();
        (_, _layers.kept_textures, _layers.kept_texture_bytes) = compositor.backdrop_stats();
      }
    }
    if self.clip_globals.end_frame() {
      let clip_globals = &self.clip_globals;
      self.quad_clip_bind_groups.retain(|key, _| clip_globals.contains(key));
      self.glyph_clip_bind_groups.retain(|key, _| clip_globals.contains(key));
      #[cfg(feature = "raster")]
      self
        .image_clip_bind_groups
        .retain(|key, _| clip_globals.contains(&key.clip));
    }
    self.scratch_ordered_draws = ordered_draws;
    self.layer_plan = layer_plan;
    let _encode_dur = profile_elapsed!(_encode_start);
    #[cfg(feature = "perf_profile")]
    drop(_encode_phase);

    // A frame presented with alpha is premultiplied: see `frame_capture::finish_capture`.
    #[cfg(feature = "screenshot")]
    let premultiplied = self.transparent && config.alpha_mode != wgpu::CompositeAlphaMode::Opaque;
    #[cfg(feature = "screenshot")]
    let frame_capture = self
      .pending_frame_capture
      .take()
      .and_then(|capture| encode_wgpu_frame_capture(device, &mut encoder, window_texture, config.format, capture))
      .map(|mut readback| {
        readback.premultiplied = premultiplied;
        readback
      });
    if let Some(proxy) = surface_proxy {
      proxy.put_onto(&mut encoder, &view);
    }

    #[cfg(feature = "perf_profile")]
    self.gpu_timer.resolve(&mut encoder);

    let _submit_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _submit_phase = self
      .profile_context
      .as_ref()
      .map(|context| context.phase(crate::app::profiler::Phase::RenderSubmit));
    queue.submit(std::iter::once(encoder.finish()));
    // The card's frames that were drawn before this one are let go of once the card has done this far.
    #[cfg(all(feature = "raster", any(windows, target_os = "android")))]
    self.card_leases.let_go_after(queue);
    // The textures the frame blurred backdrops into hold them from here on.
    if let Some(compositor) = self.layer_compositor.as_mut() {
      compositor.frame_submitted();
    }
    let _submit_dur = profile_elapsed!(_submit_start);
    #[cfg(feature = "perf_profile")]
    drop(_submit_phase);
    #[cfg(feature = "perf_profile")]
    self.gpu_timer.submitted();

    #[cfg(feature = "screenshot")]
    if let Some(frame_capture) = frame_capture {
      frame_capture.start(device.clone(), self.lost.clone());
    }

    let _present_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _present_phase = self
      .profile_context
      .as_ref()
      .map(|context| context.phase(crate::app::profiler::Phase::RenderPresent));
    // A device may be lost while its frame is drawn: what it was given to do tells. wgpu neither presents nor
    // discards a frame of a lost device, and keeps it; let go of with that frame out, the surface ends the
    // program under Vulkan (`Trying to destroy a SwapchainAcquireSemaphore that is still in use by a
    // SurfaceTexture`), and the engine that is to take this one's place never comes. The frame's texture is
    // destroyed first, which is what gives the frame back.
    if self.device_is_lost() {
      output.texture().destroy();
    }
    #[cfg(target_os = "macos")]
    {
      let on_screen = matches!(output, FrameTarget::Surface(_));
      self.resizing.has_shown |= on_screen;
      if on_screen && self.resizing.with_window && !left_to_ui {
        self.resizing.presented_in_transaction(surface);
      }
      if left_to_ui {
        let queue = queue.clone();
        self.resizing.present = Some(Box::new(move || {
          let _own = app_errors::OwnWork::begin();
          output.present(&queue);
        }));
      } else {
        output.present(queue);
      }
    }
    #[cfg(not(target_os = "macos"))]
    output.present(queue);
    let _present_dur = profile_elapsed!(_present_start);
    #[cfg(feature = "perf_profile")]
    drop(_present_phase);

    profile_if! {
      self.last_profile = RenderProfile {
        init: _init_dur,
        acquire: _acquire_dur,
        canvas: _canvas_profile,
        globals_upload: _globals_dur,
        atlas_upload: _atlas_dur,
        glyph_atlas_upload_bytes: _atlas_upload_bytes,
        glyph_atlas_upload_rects: _atlas_upload_rects,
        glyph_atlas_full_uploads: _atlas_full_uploads,
        glyph_atlas_arena_uploads: 0,
        glyph_atlas_dedicated_uploads: 0,
        draw_calls: _draw_calls,
        buffer_upload: _buffer_upload_dur,
        image_upload: _image_texture_upload_dur,
        encode: _encode_dur,
        submit: _submit_dur,
        present: _present_dur,
        total: profile_elapsed!(_total_start),
      };
      self.last_layer_profile = _layers;
    }
    true
  }

  #[cfg(feature = "screenshot")]
  fn supports_frame_capture(&self) -> bool {
    true
  }

  #[cfg(feature = "screenshot")]
  fn render_with_capture(
    &mut self,
    list: &RenderList,
    window: WindowHandle<'_>,
    display: DisplayHandle<'_>,
    capture: Option<RenderFrameCapture>,
  ) -> bool {
    if let Some(previous) = std::mem::replace(&mut self.pending_frame_capture, capture) {
      previous.target.fail("superseded before a frame was rendered");
    }
    self.render(list, window, display)
  }

  /// Also where the device is whole and of another card than the one a device was lost on, once that card
  /// makes a device again: the engine that takes this one's place draws on it.
  /// Every engine on another card says so once one of them found that: a window that is not drawn now asks
  /// nothing, and goes back with the one that asked.
  fn lost(&self) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if self.displaced && device_loss::the_card_gave() {
      return true;
    }
    self.device_is_lost() || self.card_is_back
  }

  #[cfg(windows)]
  fn frame_slot_waitable(&self) -> Option<std::os::windows::io::RawHandle> {
    if self.frame_slot_waited {
      return None;
    }
    // See `frame_latency_waitable`: the surface is reconfigured only on the thread that draws with it.
    self
      .surface
      .as_ref()
      .and_then(frame_latency_waitable)
      .map(|handle| handle.0)
  }

  fn frame_slot_taken(&mut self) {
    if self.surface.is_some() {
      self.frame_slot_waited = true;
    }
  }

  fn release_window_surface(&mut self) {
    let _own = app_errors::OwnWork::begin();
    if let Some(device) = &self.device {
      device_loss::asked(device, Some(&self.lost), wgpu::PollType::Poll);
    }
    self.surface_config = None;
    self.surface = None;
    #[cfg(windows)]
    {
      self.composition = None;
    }
    #[cfg(target_os = "macos")]
    {
      self.window_layer = None;
      self.resizing = Resizing::default();
    }
    self.frame_slot_waited = false;
  }

  fn wants_redraw(&self) -> bool {
    self.frame_extensions.iter().any(|entry| entry.extension.wants_redraw())
  }

  #[cfg(feature = "perf_profile")]
  fn last_profile(&self) -> Option<RenderProfile> {
    Some(self.last_profile)
  }

  #[cfg(feature = "perf_profile")]
  fn layer_profile(&self) -> Option<crate::app::profile_types::LayerProfile> {
    Some(self.last_layer_profile)
  }
}

/// How the frames of a window being resized are shown on macOS: see `WgpuRenderEngine::show_with_the_window`.
#[cfg(target_os = "macos")]
struct Resizing {
  transaction: crate::app::window_layer::WindowTransaction,
  /// A frame was presented on the surface.
  has_shown: bool,
  /// How many frames were drawn since the last that was shown with a new size.
  settled: u32,
  /// The frame being drawn is shown with the window's new size.
  with_window: bool,
  /// The next frame's present is left to who asked for it.
  leave_present: bool,
  /// The present that was left.
  present: Option<Box<dyn FnOnce() + Send>>,
}

#[cfg(target_os = "macos")]
impl Default for Resizing {
  fn default() -> Self {
    Self {
      transaction: Default::default(),
      has_shown: false,
      settled: Self::SETTLED,
      with_window: false,
      leave_present: false,
      present: None,
    }
  }
}

#[cfg(target_os = "macos")]
impl Resizing {
  /// How many frames of one size say that the window is not being resized any more.
  const SETTLED: u32 = 30;

  fn presented_in_transaction(&mut self, surface: &wgpu::Surface<'_>) {
    // SAFETY: the layer is asked for its size.
    if let Some(surface) = unsafe { surface.as_hal::<wgpu::hal::api::Metal>() } {
      self.transaction.presented(&surface.render_layer().lock());
    }
  }
}

/// Where a frame is drawn: the window surface's texture, or a texture of the surface's size and format that a capture
/// is taken from and that is never shown.
enum FrameTarget {
  Surface(wgpu::SurfaceTexture),
  Offscreen(wgpu::Texture),
}

impl FrameTarget {
  fn texture(&self) -> &wgpu::Texture {
    match self {
      Self::Surface(output) => &output.texture,
      Self::Offscreen(texture) => texture,
    }
  }

  fn present(self, queue: &wgpu::Queue) {
    if let Self::Surface(output) = self {
      queue.present(output);
    }
  }
}

#[cfg(feature = "screenshot")]
struct WgpuFrameCaptureReadback {
  buffer: wgpu::Buffer,
  format: wgpu::TextureFormat,
  padded_bytes_per_row: u32,
  capture: RenderFrameCapture,
  /// Whether the frame's colour is premultiplied by its alpha: a transparent window's.
  premultiplied: bool,
}

#[cfg(feature = "screenshot")]
impl WgpuFrameCaptureReadback {
  fn start(self, device: wgpu::Device, lost: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    std::thread::spawn(move || {
      let slice = self.buffer.slice(..);
      let (sender, receiver) = std::sync::mpsc::channel();
      slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
      });
      // A device that is lost gives no pixels, and asking it would end this thread with nothing said to
      // whoever waits for the screenshot.
      if !device_loss::asked(&device, Some(&lost), wgpu::PollType::wait_indefinitely()) {
        self.capture.target.fail("the graphics device was lost");
        return;
      }
      match receiver.recv() {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
          self
            .capture
            .target
            .fail(format!("failed to map screenshot readback buffer: {error:?}"));
          return;
        }
        Err(error) => {
          self
            .capture
            .target
            .fail(format!("failed to receive screenshot readback result: {error}"));
          return;
        }
      }

      let data = match slice.get_mapped_range() {
        Ok(data) => data,
        Err(error) => {
          self
            .capture
            .target
            .fail(format!("failed to read the screenshot's readback buffer: {error}"));
          return;
        }
      };
      let bgra = matches!(
        self.format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
      );
      let pixels = crate::app::frame_capture::capture_rows_to_rgba(
        &data,
        self.padded_bytes_per_row as usize,
        self.capture.width,
        self.capture.height,
        bgra,
      );
      drop(data);
      self.buffer.unmap();

      crate::app::frame_capture::finish_capture(pixels, &self.capture, self.premultiplied);
    });
  }
}

#[cfg(feature = "screenshot")]
fn encode_wgpu_frame_capture(
  device: &wgpu::Device,
  encoder: &mut wgpu::CommandEncoder,
  texture: &wgpu::Texture,
  format: wgpu::TextureFormat,
  capture: RenderFrameCapture,
) -> Option<WgpuFrameCaptureReadback> {
  if capture.width == 0 || capture.height == 0 {
    capture.target.fail("capture region is empty");
    return None;
  }

  let bytes_per_pixel = 4_u32;
  let unpadded_bytes_per_row = capture.width * bytes_per_pixel;
  let padded_bytes_per_row =
    crate::app::frame_capture::align_capture_row_pitch(unpadded_bytes_per_row, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
  let buffer_size = padded_bytes_per_row as u64 * capture.height as u64;
  let buffer = device.create_buffer(&wgpu::BufferDescriptor {
    label: Some("lurq_screenshot_frame_capture"),
    size: buffer_size,
    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    mapped_at_creation: false,
  });

  encoder.copy_texture_to_buffer(
    wgpu::TexelCopyTextureInfo {
      texture,
      mip_level: 0,
      origin: wgpu::Origin3d {
        x: capture.x,
        y: capture.y,
        z: 0,
      },
      aspect: wgpu::TextureAspect::All,
    },
    wgpu::TexelCopyBufferInfo {
      buffer: &buffer,
      layout: wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(padded_bytes_per_row),
        rows_per_image: Some(capture.height),
      },
    },
    wgpu::Extent3d {
      width: capture.width,
      height: capture.height,
      depth_or_array_layers: 1,
    },
  );

  Some(WgpuFrameCaptureReadback {
    premultiplied: false,
    buffer,
    format,
    padded_bytes_per_row,
    capture,
  })
}

#[cfg(feature = "raster")]
fn create_external_rgba_cached_image_texture(
  device: &wgpu::Device,
  image_bgl: &wgpu::BindGroupLayout,
  image_sampler: &wgpu::Sampler,
  globals_buffer: &wgpu::Buffer,
  snapshot: crate::images::WgpuExternalImageSnapshot,
) -> Option<CachedImageTexture> {
  // The view may be of another device: one an app gave before a loss, which nothing of this device binds.
  let bind_group = device_loss::taken(device, || {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("lurq_external_img_bg"),
      layout: image_bgl,
      entries: &[
        wgpu::BindGroupEntry {
          binding: 0,
          resource: globals_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
          binding: 1,
          resource: wgpu::BindingResource::TextureView(&snapshot.view),
        },
        wgpu::BindGroupEntry {
          binding: 2,
          resource: wgpu::BindingResource::Sampler(image_sampler),
        },
      ],
    })
  })?;
  Some(CachedImageTexture::ExternalRgba {
    bind_group,
    view: snapshot.view,
    width: snapshot.width,
    height: snapshot.height,
    version: snapshot.version,
  })
}

#[cfg(feature = "raster")]
fn create_rgba_cached_image_texture(
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  image_bgl: &wgpu::BindGroupLayout,
  image_sampler: &wgpu::Sampler,
  globals_buffer: &wgpu::Buffer,
  image: &crate::images::ImageCmd,
) -> CachedImageTexture {
  let frame = create_rgba_frame_texture(
    device,
    queue,
    image_bgl,
    image_sampler,
    globals_buffer,
    image.image_width,
    image.image_height,
    &image.data,
  );
  let animation_frames = image.animation_frames.as_ref().and_then(|frames| {
    (frames.len() > 1).then(|| {
      frames
        .iter()
        .map(|frame| {
          create_rgba_frame_texture(
            device,
            queue,
            image_bgl,
            image_sampler,
            globals_buffer,
            image.image_width,
            image.image_height,
            frame,
          )
        })
        .collect()
    })
  });

  CachedImageTexture::Rgba {
    bind_group: frame.bind_group,
    view: frame.view,
    texture: frame.texture,
    animation_frames,
    width: image.image_width,
    height: image.image_height,
    frame_index: image.frame_index,
    version: image.version,
  }
}

#[cfg(feature = "raster")]
fn create_rgba_frame_texture(
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  image_bgl: &wgpu::BindGroupLayout,
  image_sampler: &wgpu::Sampler,
  globals_buffer: &wgpu::Buffer,
  width: u32,
  height: u32,
  data: &[u8],
) -> CachedRgbaFrame {
  let texture = device.create_texture(&wgpu::TextureDescriptor {
    label: Some("lurq_img"),
    size: wgpu::Extent3d {
      width,
      height,
      depth_or_array_layers: 1,
    },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: wgpu::TextureFormat::Rgba8UnormSrgb,
    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    view_formats: &[],
    texture_binding_view_dimension: None,
  });
  write_rgba_texture_data(queue, &texture, width, height, data);
  let view = texture.create_view(&Default::default());
  let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
    label: Some("lurq_img_bg"),
    layout: image_bgl,
    entries: &[
      wgpu::BindGroupEntry {
        binding: 0,
        resource: globals_buffer.as_entire_binding(),
      },
      wgpu::BindGroupEntry {
        binding: 1,
        resource: wgpu::BindingResource::TextureView(&view),
      },
      wgpu::BindGroupEntry {
        binding: 2,
        resource: wgpu::BindingResource::Sampler(image_sampler),
      },
    ],
  });
  CachedRgbaFrame {
    bind_group,
    view,
    texture,
  }
}

#[cfg(feature = "raster")]
fn create_nv12_cached_image_texture(
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  nv12_image_bgl: &wgpu::BindGroupLayout,
  #[cfg_attr(not(any(target_os = "macos", target_os = "ios")), allow(unused_variables))]
  image_bgl: &wgpu::BindGroupLayout,
  image_sampler: &wgpu::Sampler,
  globals_buffer: &wgpu::Buffer,
  image: &crate::images::ImageCmd,
) -> Option<CachedImageTexture> {
  if image.image_width == 0 || image.image_height == 0 {
    return None;
  }
  // A pixel buffer's frame, of any size: its planes are opened as they are, or its one of red, green and blue.
  #[cfg(any(target_os = "macos", target_os = "ios"))]
  if matches!(
    image.native.as_ref().map(crate::images::NativeImageData::backend),
    Some(crate::images::NativeImageBackend::MacosCvPixelBufferNv12)
  ) {
    return create_macos_native_nv12_cached_image_texture(
      device,
      nv12_image_bgl,
      image_bgl,
      image_sampler,
      globals_buffer,
      image,
    );
  }
  if !image.image_width.is_multiple_of(2) || !image.image_height.is_multiple_of(2) {
    return None;
  }
  // The frames of the card are opened before the images are drawn, and are not made here.
  if is_card_frames(image) {
    return None;
  }

  let y_texture = device.create_texture(&wgpu::TextureDescriptor {
    label: Some("lurq_nv12_y"),
    size: wgpu::Extent3d {
      width: image.image_width,
      height: image.image_height,
      depth_or_array_layers: 1,
    },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: wgpu::TextureFormat::R8Unorm,
    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    view_formats: &[],
    texture_binding_view_dimension: None,
  });
  let uv_texture = device.create_texture(&wgpu::TextureDescriptor {
    label: Some("lurq_nv12_uv"),
    size: wgpu::Extent3d {
      width: image.image_width / 2,
      height: image.image_height / 2,
      depth_or_array_layers: 1,
    },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: wgpu::TextureFormat::Rg8Unorm,
    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    view_formats: &[],
    texture_binding_view_dimension: None,
  });
  if !write_nv12_image_textures(queue, &y_texture, &uv_texture, image) {
    return None;
  }
  let y_view = y_texture.create_view(&Default::default());
  let uv_view = uv_texture.create_view(&Default::default());
  let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
    label: Some("lurq_nv12_img_bg"),
    layout: nv12_image_bgl,
    entries: &[
      wgpu::BindGroupEntry {
        binding: 0,
        resource: globals_buffer.as_entire_binding(),
      },
      wgpu::BindGroupEntry {
        binding: 1,
        resource: wgpu::BindingResource::TextureView(&y_view),
      },
      wgpu::BindGroupEntry {
        binding: 2,
        resource: wgpu::BindingResource::TextureView(&uv_view),
      },
      wgpu::BindGroupEntry {
        binding: 3,
        resource: wgpu::BindingResource::Sampler(image_sampler),
      },
    ],
  });
  Some(CachedImageTexture::Nv12 {
    bind_group,
    color: [0.0, 0.0],
    y_view,
    uv_view,
    y_texture,
    uv_texture,
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    _macos_native: None,
    width: image.image_width,
    height: image.image_height,
    frame_index: image.frame_index,
    version: image.version,
  })
}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
fn create_macos_native_nv12_cached_image_texture(
  device: &wgpu::Device,
  nv12_image_bgl: &wgpu::BindGroupLayout,
  image_bgl: &wgpu::BindGroupLayout,
  image_sampler: &wgpu::Sampler,
  globals_buffer: &wgpu::Buffer,
  image: &crate::images::ImageCmd,
) -> Option<CachedImageTexture> {
  let native = image.native.as_ref()?.clone();
  // One buffer the app gave, or the frame of a video that is shown now: none before its first.
  let buffer = match native.payload::<crate::images::CvPixelBufferFrames>() {
    Some(frames) => frames.shown()?,
    None => native
      .payload::<crate::images::MacosCvPixelBufferNv12Image>()?
      .pixel_buffer
      .clone(),
  };
  // A frame of red, green and blue is a picture, of one view.
  // SAFETY: the buffer is held for as long as this runs.
  if unsafe { video_color::is_bgra(buffer.as_ptr()) } {
    return create_macos_native_bgra_cached_image_texture(
      device,
      image_bgl,
      image_sampler,
      globals_buffer,
      image,
      native,
      buffer,
    );
  }
  // SAFETY: as above.
  let color = unsafe { video_color::of(buffer.as_ptr()) }?;
  // Ten bits are the high ones of sixteen, which a texture of 16-bit unorm reads as the same fraction of the range.
  let ((y_metal, y_format), (uv_metal, uv_format)) = if color.ten_bit {
    if !device.features().contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM) {
      return None;
    }
    (
      (objc2_metal::MTLPixelFormat::R16Unorm, wgpu::TextureFormat::R16Unorm),
      (objc2_metal::MTLPixelFormat::RG16Unorm, wgpu::TextureFormat::Rg16Unorm),
    )
  } else {
    (
      (objc2_metal::MTLPixelFormat::R8Unorm, wgpu::TextureFormat::R8Unorm),
      (objc2_metal::MTLPixelFormat::RG8Unorm, wgpu::TextureFormat::Rg8Unorm),
    )
  };
  let (y_texture, y_cv_texture) = create_macos_native_plane_texture(
    device,
    buffer.as_ptr(),
    image.image_width,
    image.image_height,
    0,
    y_metal,
    y_format,
    "lurq_macos_nv12_y",
  )?;
  // A picture of an odd width or height has its last column or row of color too.
  let (uv_texture, uv_cv_texture) = create_macos_native_plane_texture(
    device,
    buffer.as_ptr(),
    image.image_width.div_ceil(2),
    image.image_height.div_ceil(2),
    1,
    uv_metal,
    uv_format,
    "lurq_macos_nv12_uv",
  )?;
  let y_view = y_texture.create_view(&Default::default());
  let uv_view = uv_texture.create_view(&Default::default());
  let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
    label: Some("lurq_macos_nv12_img_bg"),
    layout: nv12_image_bgl,
    entries: &[
      wgpu::BindGroupEntry {
        binding: 0,
        resource: globals_buffer.as_entire_binding(),
      },
      wgpu::BindGroupEntry {
        binding: 1,
        resource: wgpu::BindingResource::TextureView(&y_view),
      },
      wgpu::BindGroupEntry {
        binding: 2,
        resource: wgpu::BindingResource::TextureView(&uv_view),
      },
      wgpu::BindGroupEntry {
        binding: 3,
        resource: wgpu::BindingResource::Sampler(image_sampler),
      },
    ],
  });
  Some(CachedImageTexture::Nv12 {
    bind_group,
    color: color.shader(),
    y_view,
    uv_view,
    y_texture,
    uv_texture,
    _macos_native: Some(MacosNativeNv12Texture {
      _native: native,
      _buffer: buffer,
      _y_cv_texture: y_cv_texture,
      _uv_cv_texture: uv_cv_texture,
    }),
    width: image.image_width,
    height: image.image_height,
    frame_index: image.frame_index,
    version: image.version,
  })
}

/// The texture of a frame of red, green and blue in a pixel buffer, read as sRGB, as a picture's is.
#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
fn create_macos_native_bgra_cached_image_texture(
  device: &wgpu::Device,
  image_bgl: &wgpu::BindGroupLayout,
  image_sampler: &wgpu::Sampler,
  globals_buffer: &wgpu::Buffer,
  image: &crate::images::ImageCmd,
  native: crate::images::NativeImageData,
  buffer: crate::images::MacosCvPixelBuffer,
) -> Option<CachedImageTexture> {
  // The picture's size, the part of the buffer from its top left a decoder's picture is (a codec's 1088 rows hold
  // 1080). Frames another renderer draws to their box have no picture of their own: the buffer is all of it.
  let (width, height) = if native.is_shapeless() {
    buffer.size()
  } else {
    let (buffer_width, buffer_height) = buffer.size();
    (
      image.image_width.min(buffer_width),
      image.image_height.min(buffer_height),
    )
  };
  let (texture, cv_texture) = create_macos_native_plane_texture(
    device,
    buffer.as_ptr(),
    width,
    height,
    0,
    objc2_metal::MTLPixelFormat::BGRA8Unorm_sRGB,
    wgpu::TextureFormat::Bgra8UnormSrgb,
    "lurq_macos_bgra",
  )?;
  let view = texture.create_view(&Default::default());
  let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
    label: Some("lurq_macos_bgra_img_bg"),
    layout: image_bgl,
    entries: &[
      wgpu::BindGroupEntry {
        binding: 0,
        resource: globals_buffer.as_entire_binding(),
      },
      wgpu::BindGroupEntry {
        binding: 1,
        resource: wgpu::BindingResource::TextureView(&view),
      },
      wgpu::BindGroupEntry {
        binding: 2,
        resource: wgpu::BindingResource::Sampler(image_sampler),
      },
    ],
  });
  Some(CachedImageTexture::CvRgba {
    bind_group,
    view,
    _held: MacosNativeRgbaTexture {
      _native: native,
      _buffer: buffer,
      _cv_texture: cv_texture,
    },
    version: image.version,
  })
}

#[cfg(all(feature = "raster", any(target_os = "macos", target_os = "ios")))]
fn create_macos_native_plane_texture(
  device: &wgpu::Device,
  pixel_buffer: CVPixelBufferRef,
  width: u32,
  height: u32,
  plane_index: usize,
  metal_format: objc2_metal::MTLPixelFormat,
  wgpu_format: wgpu::TextureFormat,
  label: &'static str,
) -> Option<(wgpu::Texture, CvMetalTexture)> {
  // wgpu 29 returns a HAL guard and uses objc2 Metal protocol objects.
  // Clone the retained device before releasing the guard; the CoreVideo cache
  // and textures must originate from the same Metal device as wgpu.
  let raw_device = unsafe { device.as_hal::<wgpu_hal::api::Metal>() }?.raw_device().clone();
  // One cache of textures for a device, kept: a video asks it for two textures a frame.
  let device_ptr = Retained::as_ptr(&raw_device) as usize;
  let cache = CV_TEXTURE_CACHE.with(|kept| {
    let mut kept = kept.borrow_mut();
    if let Some((of, cache)) = kept.as_ref()
      && *of == device_ptr
    {
      return Some(cache.ptr);
    }
    let mut cache = std::ptr::null_mut();
    let status = unsafe {
      CVMetalTextureCacheCreate(
        kCFAllocatorDefault,
        std::ptr::null(),
        Retained::as_ptr(&raw_device).cast_mut().cast(),
        std::ptr::null(),
        &mut cache,
      )
    };
    if status != 0 || cache.is_null() {
      return None;
    }
    *kept = Some((device_ptr, CvMetalTextureCache { ptr: cache }));
    Some(cache)
  })?;

  let mut cv_texture = std::ptr::null_mut();
  let status = unsafe {
    CVMetalTextureCacheCreateTextureFromImage(
      kCFAllocatorDefault,
      cache,
      pixel_buffer,
      std::ptr::null(),
      metal_format,
      width as usize,
      height as usize,
      plane_index,
      &mut cv_texture,
    )
  };
  if status != 0 || cv_texture.is_null() {
    return None;
  }

  let metal_texture_ptr = unsafe { CVMetalTextureGetTexture(cv_texture) };
  if metal_texture_ptr.is_null() {
    unsafe {
      CFRelease(cv_texture.cast());
    }
    return None;
  }
  // CVMetalTextureGetTexture returns a borrowed Objective-C texture. Retain it
  // for wgpu independently of the CVMetalTexture owner retained below.
  let metal_texture: Retained<ProtocolObject<dyn objc2_metal::MTLTexture>> =
    unsafe { Retained::retain(metal_texture_ptr.cast()).expect("non-null CoreVideo Metal texture") };
  let hal_texture = unsafe {
    wgpu_hal::metal::Device::texture_from_raw(
      metal_texture,
      wgpu_format,
      objc2_metal::MTLTextureType::Type2D,
      1,
      1,
      wgpu_hal::CopyExtent {
        width,
        height,
        depth: 1,
      },
      None,
    )
  };
  let texture = unsafe {
    device.create_texture_from_hal::<wgpu_hal::api::Metal>(
      hal_texture,
      &wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
          width,
          height,
          depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu_format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
      },
      wgpu::TextureUses::UNINITIALIZED,
      true,
    )
  };
  Some((texture, CvMetalTexture { ptr: cv_texture }))
}

#[cfg(feature = "raster")]
fn write_rgba_image_texture(queue: &wgpu::Queue, texture: &wgpu::Texture, image: &crate::images::ImageCmd) {
  write_rgba_texture_data(queue, texture, image.image_width, image.image_height, &image.data);
}

#[cfg(feature = "raster")]
fn write_rgba_texture_data(queue: &wgpu::Queue, texture: &wgpu::Texture, width: u32, height: u32, data: &[u8]) {
  queue.write_texture(
    wgpu::TexelCopyTextureInfo {
      texture,
      mip_level: 0,
      origin: wgpu::Origin3d::ZERO,
      aspect: wgpu::TextureAspect::All,
    },
    data,
    wgpu::TexelCopyBufferLayout {
      offset: 0,
      bytes_per_row: Some(width * 4),
      rows_per_image: Some(height),
    },
    wgpu::Extent3d {
      width,
      height,
      depth_or_array_layers: 1,
    },
  );
}

/// The shader of a picture of three planes: the NV12 one, with the two of color read from two textures.
#[cfg(feature = "raster")]
fn i420_shader_source() -> String {
  i420_from_nv12(concat!(
    include_str!("shaders/image_nv12.wgsl"),
    include_str!("shaders/yuv.wgsl")
  ))
}

/// The I420 shader made of the NV12 one's source. A checkout may hold that source with CRLF line ends (Git's
/// `core.autocrlf` on Windows): its lines are read as LF ones, or the parts replaced below are not found in it.
#[cfg(feature = "raster")]
fn i420_from_nv12(nv12: &str) -> String {
  let nv12 = nv12.replace("\r\n", "\n");
  let bindings = "@group(0) @binding(2) var uv_tex: texture_2d<f32>;\n@group(0) @binding(3) var img_sampler: sampler;";
  let sample = "let uv = textureSample(uv_tex, img_sampler, in.uv).rg;";
  assert!(
    nv12.contains(bindings) && nv12.contains(sample),
    "the NV12 shader reads its color as it did"
  );
  nv12
    .replace(
      bindings,
      "@group(0) @binding(2) var u_tex: texture_2d<f32>;\n@group(0) @binding(3) var v_tex: texture_2d<f32>;\n\
       @group(0) @binding(4) var img_sampler: sampler;",
    )
    .replace(
      sample,
      "let uv = vec2<f32>(textureSample(u_tex, img_sampler, in.uv).r, textureSample(v_tex, img_sampler, in.uv).r);",
    )
}

/// The bind group of a picture of three planes, with the globals of its draw.
#[cfg(feature = "raster")]
fn i420_bind_group(
  device: &wgpu::Device,
  layout: &wgpu::BindGroupLayout,
  globals: &wgpu::Buffer,
  planes: [&wgpu::TextureView; 3],
  sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
  let view = |binding, view| wgpu::BindGroupEntry {
    binding,
    resource: wgpu::BindingResource::TextureView(view),
  };
  device.create_bind_group(&wgpu::BindGroupDescriptor {
    label: Some("lurq_i420_image_bg"),
    layout,
    entries: &[
      wgpu::BindGroupEntry {
        binding: 0,
        resource: globals.as_entire_binding(),
      },
      view(1, planes[0]),
      view(2, planes[1]),
      view(3, planes[2]),
      wgpu::BindGroupEntry {
        binding: 4,
        resource: wgpu::BindingResource::Sampler(sampler),
      },
    ],
  })
}

/// The textures of a picture of memory of three planes, with its first frame in them.
#[cfg(feature = "raster")]
fn create_i420_cached_image_texture(
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  i420_image_bgl: &wgpu::BindGroupLayout,
  image_sampler: &wgpu::Sampler,
  globals_buffer: &wgpu::Buffer,
  image: &crate::images::ImageCmd,
) -> Option<CachedImageTexture> {
  let (width, height) = (image.image_width, image.image_height);
  if width == 0 || height == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
    return None;
  }
  let plane = |label, width, height| {
    device.create_texture(&wgpu::TextureDescriptor {
      label: Some(label),
      size: wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
      },
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: wgpu::TextureFormat::R8Unorm,
      usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
      view_formats: &[],
      texture_binding_view_dimension: None,
    })
  };
  let textures = [
    plane("lurq_i420_y", width, height),
    plane("lurq_i420_u", width / 2, height / 2),
    plane("lurq_i420_v", width / 2, height / 2),
  ];
  if !write_i420_image_textures(queue, &textures, image) {
    return None;
  }
  let [y_view, u_view, v_view] = textures
    .each_ref()
    .map(|texture| texture.create_view(&Default::default()));
  let bind_group = i420_bind_group(
    device,
    i420_image_bgl,
    globals_buffer,
    [&y_view, &u_view, &v_view],
    image_sampler,
  );
  Some(CachedImageTexture::I420 {
    bind_group,
    y_view,
    u_view,
    v_view,
    textures,
    width,
    height,
    frame_index: image.frame_index,
    version: image.version,
  })
}

/// Sends the three planes of `image` to its textures as they are laid out: no pass over them on the processor.
#[cfg(feature = "raster")]
fn write_i420_image_textures(
  queue: &wgpu::Queue,
  textures: &[wgpu::Texture; 3],
  image: &crate::images::ImageCmd,
) -> bool {
  let (width, height) = (image.image_width, image.image_height);
  let gray = width as usize * height as usize;
  let color = gray / 4;
  if image.data.len() < gray + 2 * color {
    return false;
  }
  let planes = [
    (&textures[0], 0, width, height),
    (&textures[1], gray, width / 2, height / 2),
    (&textures[2], gray + color, width / 2, height / 2),
  ];
  for (texture, start, plane_width, plane_height) in planes {
    queue.write_texture(
      texture.as_image_copy(),
      &image.data[start..start + plane_width as usize * plane_height as usize],
      wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(plane_width),
        rows_per_image: Some(plane_height),
      },
      wgpu::Extent3d {
        width: plane_width,
        height: plane_height,
        depth_or_array_layers: 1,
      },
    );
  }
  true
}

#[cfg(feature = "raster")]
fn write_nv12_image_textures(
  queue: &wgpu::Queue,
  y_texture: &wgpu::Texture,
  uv_texture: &wgpu::Texture,
  image: &crate::images::ImageCmd,
) -> bool {
  let y_len = image.image_width as usize * image.image_height as usize;
  let uv_len = y_len / 2;
  if image.data.len() < y_len + uv_len {
    return false;
  }
  queue.write_texture(
    wgpu::TexelCopyTextureInfo {
      texture: y_texture,
      mip_level: 0,
      origin: wgpu::Origin3d::ZERO,
      aspect: wgpu::TextureAspect::All,
    },
    &image.data[..y_len],
    wgpu::TexelCopyBufferLayout {
      offset: 0,
      bytes_per_row: Some(image.image_width),
      rows_per_image: Some(image.image_height),
    },
    wgpu::Extent3d {
      width: image.image_width,
      height: image.image_height,
      depth_or_array_layers: 1,
    },
  );
  queue.write_texture(
    wgpu::TexelCopyTextureInfo {
      texture: uv_texture,
      mip_level: 0,
      origin: wgpu::Origin3d::ZERO,
      aspect: wgpu::TextureAspect::All,
    },
    &image.data[y_len..y_len + uv_len],
    wgpu::TexelCopyBufferLayout {
      offset: 0,
      bytes_per_row: Some(image.image_width),
      rows_per_image: Some(image.image_height / 2),
    },
    wgpu::Extent3d {
      width: image.image_width / 2,
      height: image.image_height / 2,
      depth_or_array_layers: 1,
    },
  );
  true
}

/// The format lurq renders the surface through: the surface's own format
/// without an sRGB suffix. Shaders write sRGB-encoded colour, so alpha blending
/// mixes encoded values like CSS instead of linear light.
fn render_target_format(surface_format: wgpu::TextureFormat) -> wgpu::TextureFormat {
  surface_format.remove_srgb_suffix()
}

/// How the surface's alpha is taken. An opaque window's is the surface's first. A transparent window's frame is
/// premultiplied (it is cleared to nothing and drawn over with `ALPHA_BLENDING`, whose colour over nothing is the
/// premultiplied colour): it is presented so where the surface lets it, else as the platform takes alpha from a
/// window (`Inherit`), else as straight alpha, which keeps the frame's alpha at least.
fn surface_alpha_mode(modes: &[wgpu::CompositeAlphaMode], transparent: bool) -> wgpu::CompositeAlphaMode {
  use wgpu::CompositeAlphaMode::{Inherit, PostMultiplied, PreMultiplied};
  let first = modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Opaque);
  if !transparent {
    return first;
  }
  [PreMultiplied, Inherit, PostMultiplied]
    .into_iter()
    .find(|mode| modes.contains(mode))
    .unwrap_or(first)
}

#[cfg(test)]
mod alpha_mode_tests {
  use wgpu::CompositeAlphaMode::{Auto, Inherit, Opaque, PostMultiplied, PreMultiplied};

  use super::surface_alpha_mode;

  #[test]
  fn an_opaque_window_takes_the_surfaces_first_mode() {
    assert_eq!(surface_alpha_mode(&[Opaque], false), Opaque);
    assert_eq!(surface_alpha_mode(&[Auto, Opaque, PreMultiplied], false), Auto);
  }

  #[test]
  fn a_transparent_window_is_presented_premultiplied_where_the_surface_lets_it() {
    // A composition swap chain on Windows.
    assert_eq!(
      surface_alpha_mode(&[Auto, Inherit, Opaque, PostMultiplied, PreMultiplied], true),
      PreMultiplied
    );
    assert_eq!(surface_alpha_mode(&[Opaque, Inherit], true), Inherit);
    assert_eq!(surface_alpha_mode(&[Opaque, PostMultiplied], true), PostMultiplied);
    // A window's own swap chain takes no alpha: it stays opaque.
    assert_eq!(surface_alpha_mode(&[Opaque], true), Opaque);
  }
}

/// The clear value for the non-sRGB render target: the colour's sRGB channels.
fn wgpu_clear_color(color: crate::node::color::Color) -> wgpu::Color {
  let [r, g, b, a] = color.to_f32_array();
  wgpu::Color {
    r: r as f64,
    g: g as f64,
    b: b as f64,
    a: a as f64,
  }
}

/// Globals for a draw clipped by `clip`, already in `space`'s pixels.
fn globals_for_clip(clip: crate::layout::quad::ClipRect, space: &TargetSpace) -> Globals {
  Globals::for_clip(space.viewport(), clip)
}

fn rounded_clip_needs_shader(clip: crate::layout::quad::ClipRect) -> bool {
  clip.is_rounded()
}

/// Whether a draw into `space` needs globals of its own: the shared ones
/// describe the whole window and no rounded clip.
fn needs_clip_globals(clip: crate::layout::quad::ClipRect, space: &TargetSpace) -> bool {
  !space.is_window() || rounded_clip_needs_shader(clip)
}

/// Frames a clip's buffer may stay unused before it is released.
const CLIP_GLOBALS_IDLE_FRAMES: u64 = 120;

/// Frames a clip's buffer stays unused before it is written with the globals of another clip: one of a frame
/// submitted already, so that a write never reaches a draw of the frame being encoded (issue #387).
const CLIP_GLOBALS_REUSE_AFTER: u64 = 2;

/// Uniform buffers holding the globals of clipped draws and of draws into layers, found by their contents.
///
/// The globals of a draw into a layer hold where the layer is on the window, so a layer that moves by fractions of a
/// pixel has globals it never had on every frame. A buffer unused for [`CLIP_GLOBALS_REUSE_AFTER`] frames is written
/// with them in place of a new buffer, and keeps its [`ClipSlot`], so what is bound to it stays too: a layer that
/// slides for a hundred frames holds two frames' buffers, not a hundred.
#[derive(Default)]
struct ClipGlobalsCache {
  slots: Vec<Option<ClipGlobalsSlot>>,
  by_key: std::collections::HashMap<ClipGlobalsKey, ClipSlot>,
  frame: u64,
}

/// One buffer of [`ClipGlobalsCache`]: the globals it holds and the frame that used it last.
struct ClipGlobalsSlot {
  buffer: wgpu::Buffer,
  key: ClipGlobalsKey,
  last_used: u64,
}

impl ClipGlobalsCache {
  /// The buffer of the globals of a draw into `space` clipped by `clip` (window pixels).
  fn get(
    &mut self,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    clip: crate::layout::quad::ClipRect,
    space: &TargetSpace,
  ) -> (ClipSlot, &wgpu::Buffer) {
    let globals = globals_for_clip(space.clip(clip), space);
    let key = clip_globals_key(&globals);
    let frame = self.frame;
    let slot = match self.by_key.get(&key) {
      Some(slot) => *slot,
      None => {
        // The buffer unused longest, where one is unused for long enough; else a new one.
        let reused = self
          .slots
          .iter()
          .enumerate()
          .filter_map(|(index, slot)| Some((index, slot.as_ref()?.last_used)))
          .filter(|(_, last_used)| frame - last_used >= CLIP_GLOBALS_REUSE_AFTER)
          .min_by_key(|(_, last_used)| *last_used)
          .map(|(index, _)| index);
        let slot = match reused {
          Some(index) => {
            let held = self.slots[index].as_mut().expect("a slot in use");
            self.by_key.remove(&held.key);
            queue.write_buffer(&held.buffer, 0, bytemuck::bytes_of(&globals));
            held.key = key;
            ClipSlot(index as u32)
          }
          None => {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
              label: Some("lurq_clip_globals"),
              contents: bytemuck::bytes_of(&globals),
              usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let held = ClipGlobalsSlot {
              buffer,
              key,
              last_used: frame,
            };
            match self.slots.iter().position(Option::is_none) {
              Some(index) => {
                self.slots[index] = Some(held);
                ClipSlot(index as u32)
              }
              None => {
                self.slots.push(Some(held));
                ClipSlot(self.slots.len() as u32 - 1)
              }
            }
          }
        };
        self.by_key.insert(key, slot);
        slot
      }
    };
    let held = self.slots[slot.0 as usize].as_mut().expect("a slot in use");
    held.last_used = frame;
    (slot, &held.buffer)
  }

  /// Whether `slot` still holds a buffer: what was bound to it is dropped once it does not.
  fn contains(&self, slot: &ClipSlot) -> bool {
    self.slots.get(slot.0 as usize).is_some_and(Option::is_some)
  }

  /// How many buffers it holds.
  #[cfg(test)]
  fn buffers(&self) -> usize {
    self.slots.iter().flatten().count()
  }

  fn clear(&mut self) {
    self.slots.clear();
    self.by_key.clear();
  }

  /// Releases buffers unused for a while; returns whether any were, so bind groups built on them can be dropped
  /// too.
  fn end_frame(&mut self) -> bool {
    let frame = self.frame;
    self.frame += 1;
    let mut released = false;
    for slot in &mut self.slots {
      if slot
        .as_ref()
        .is_some_and(|held| frame - held.last_used > CLIP_GLOBALS_IDLE_FRAMES)
      {
        let held = slot.take().expect("checked");
        self.by_key.remove(&held.key);
        released = true;
      }
    }
    released
  }
}

fn clip_globals_key(globals: &Globals) -> ClipGlobalsKey {
  ClipGlobalsKey(bytemuck::cast(*globals))
}

/// Scissors to `clip`, already in `space`'s pixels.
fn set_scissor(pass: &mut wgpu::RenderPass<'_>, clip: crate::layout::quad::ClipRect, space: &TargetSpace) -> bool {
  let Some((x, y, width, height)) = scissor_rect(clip, space.width, space.height) else {
    return false;
  };
  pass.set_scissor_rect(x, y, width, height);
  true
}

fn scissor_rect(clip: crate::layout::quad::ClipRect, vw: f32, vh: f32) -> Option<(u32, u32, u32, u32)> {
  let viewport_w = vw.ceil().max(1.0) as u32;
  let viewport_h = vh.ceil().max(1.0) as u32;

  if clip.active {
    let left = clip.x.floor().max(0.0);
    let top = clip.y.floor().max(0.0);
    let right = (clip.x + clip.width).ceil().clamp(0.0, viewport_w as f32);
    let bottom = (clip.y + clip.height).ceil().clamp(0.0, viewport_h as f32);
    if right <= left || bottom <= top {
      return None;
    }

    let cx = left as u32;
    let cy = top as u32;
    if cx >= viewport_w || cy >= viewport_h {
      return None;
    }
    let cw = ((right - left).ceil() as u32).min(viewport_w.saturating_sub(cx));
    let ch = ((bottom - top).ceil() as u32).min(viewport_h.saturating_sub(cy));
    if cw == 0 || ch == 0 {
      return None;
    }
    Some((cx, cy, cw, ch))
  } else {
    Some((0, 0, viewport_w, viewport_h))
  }
}

fn wgpu_staged_texture_bytes(row_bytes: u32, height: u32) -> usize {
  align_up_usize(row_bytes as usize, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize) * height as usize
}

fn align_up_usize(value: usize, alignment: usize) -> usize {
  debug_assert!(alignment > 0);
  value.div_ceil(alignment) * alignment
}

#[cfg(test)]
mod tests {
  use crate::{app::render_engine::RenderEngine, layout::quad::ClipRect};

  #[test]
  fn backends_are_selected_without_initializing_excluded_loaders() {
    let engine = super::WgpuRenderEngine::new();
    assert!(engine.instance.is_none());
    #[cfg(windows)]
    assert_eq!(engine.request.backends, super::WgpuBackends::DX12);
    let engine = engine.with_backends(super::WgpuBackends::VULKAN);
    assert!(engine.instance.is_none());
    assert_eq!(engine.request.backends, super::WgpuBackends::VULKAN);
  }

  /// A device as the renderer opens one; `None` where there is none.
  fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(super::instance_descriptor(
      wgpu::Backends::PRIMARY,
      wgpu::InstanceFlags::from_build_config(),
    ));
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    pollster::block_on(adapter.request_device(&super::device_descriptor(
      &adapter,
      wgpu::Features::empty(),
      &wgpu::Limits::default(),
    )))
    .ok()
  }

  // Issue #387: a layer that moves by fractions of a pixel has clip globals it never had on every frame. Their buffers
  // are written again once unused for two frames, so a hundred frames of a slide hold a few frames' buffers, and a
  // clip drawn on every frame keeps its own.
  #[test]
  fn a_layer_that_moves_keeps_a_few_frames_of_clip_buffers() {
    let Some((device, queue)) = device() else {
      return;
    };
    let mut cache = super::ClipGlobalsCache::default();
    // A layer that stays where it is, beside the one that moves.
    let mut stays = crate::layout::opacity_layer::TargetSpace::blur_target([200, 100], 256, 128);
    stays.origin = [20.0, 20.0];
    let still = ClipRect::rect(10.0, 10.0, 100.0, 40.0);
    let (first, _) = cache.get(&device, &queue, still, &stays);
    for frame in 0..100 {
      let mut layer = crate::layout::opacity_layer::TargetSpace::blur_target([400, 300], 512, 512);
      layer.origin = [200.0, 100.0 + frame as f32 * 0.1];
      for row in 0..3 {
        cache.get(
          &device,
          &queue,
          ClipRect::rect(0.0, row as f32 * 20.0, 300.0, 20.0),
          &layer,
        );
      }
      let (again, _) = cache.get(&device, &queue, still, &stays);
      assert_eq!(again, first, "a clip drawn on every frame keeps its buffer");
      cache.end_frame();
    }
    assert!(
      cache.buffers() <= 1 + 3 * (super::CLIP_GLOBALS_REUSE_AFTER as usize + 1),
      "{} buffers",
      cache.buffers()
    );
  }

  #[test]
  fn scissor_expands_fractional_clip_to_include_bottom_right_edge() {
    assert_eq!(
      super::scissor_rect(ClipRect::rect(10.6, 20.2, 30.1, 40.6), 100.0, 100.0,),
      Some((10, 20, 31, 41))
    );
  }

  #[test]
  fn resize_defers_surface_reconfiguration_to_the_next_frame() {
    let mut engine = super::WgpuRenderEngine::new();
    engine.surface_config = Some(wgpu::SurfaceConfiguration {
      usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
      format: wgpu::TextureFormat::Bgra8UnormSrgb,
      width: 800,
      height: 600,
      present_mode: wgpu::PresentMode::Fifo,
      alpha_mode: wgpu::CompositeAlphaMode::Opaque,
      view_formats: vec![],
      desired_maximum_frame_latency: 1,
      color_space: wgpu::SurfaceColorSpace::Auto,
    });

    // A burst of size events (a live resize) only records the latest size.
    for width in (804..=1400).step_by(4) {
      engine.resize(width, 600);
    }

    let config = engine.surface_config.as_ref().unwrap();
    assert_eq!((config.width, config.height), (800, 600));
    assert_eq!((engine.width, engine.height), (1400, 600));
    assert!(engine.surface_size_pending());

    engine.resize(800, 600);
    assert!(!engine.surface_size_pending(), "back at the configured size");
  }

  #[test]
  fn resize_before_initialization_sets_initial_surface_size() {
    let mut engine = super::WgpuRenderEngine::new();

    engine.resize(1440, 900);

    assert_eq!(engine.width, 1440);
    assert_eq!(engine.height, 900);
  }

  #[test]
  fn staged_texture_bytes_uses_wgpu_row_alignment() {
    assert_eq!(super::wgpu_staged_texture_bytes(1, 3), 256 * 3);
    assert_eq!(super::wgpu_staged_texture_bytes(256, 2), 256 * 2);
    assert_eq!(super::wgpu_staged_texture_bytes(257, 2), 512 * 2);
  }

  #[test]
  fn requested_present_mode_falls_back_only_when_unsupported() {
    use super::WgpuPresentMode;

    assert_eq!(
      super::supported_present_mode(
        WgpuPresentMode::Mailbox,
        &[WgpuPresentMode::Fifo, WgpuPresentMode::Mailbox],
      ),
      WgpuPresentMode::Mailbox
    );
    assert_eq!(
      super::supported_present_mode(WgpuPresentMode::Mailbox, &[WgpuPresentMode::Fifo]),
      WgpuPresentMode::Fifo
    );
  }
}

#[cfg(feature = "raster")]
fn canvas_image_flag(native: &Option<crate::images::NativeImageData>) -> f32 {
  #[cfg(feature = "canvas")]
  if native
    .as_ref()
    .is_some_and(|n| n.backend() == crate::images::NativeImageBackend::Canvas)
  {
    return 1.;
  }
  // A card's frame of red, green and blue is in a texture whose format does not say that its bytes are encoded
  // as a screen's are, which they are, as a canvas's: taken for bytes of linear light, the frame was drawn
  // lighter than it is (a red of 255, 24, 0 as 255, 86, 0).
  #[cfg(windows)]
  if native
    .as_ref()
    .and_then(crate::images::NativeImageData::card_frames)
    .is_some_and(|frames| frames.is_rgba())
  {
    return 1.;
  }
  // So are the bytes a decoder's buffer was read into.
  #[cfg(target_os = "android")]
  if native
    .as_ref()
    .is_some_and(|n| n.backend() == crate::images::NativeImageBackend::HardwareBufferFrames)
  {
    return 1.;
  }
  let _ = native;
  0.
}
