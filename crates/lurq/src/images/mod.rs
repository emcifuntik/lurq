#[cfg(windows)]
mod card_frames;
#[cfg(feature = "image")]
mod decoded;
mod image_data;
mod render;
#[cfg(all(windows, any(feature = "wgpu", feature = "dx12")))]
mod shared_frames;
#[cfg(all(any(target_os = "macos", target_os = "ios"), feature = "wgpu"))]
mod shared_frames_apple;
#[cfg(feature = "wgpu")]
mod wgpu_external;
mod yuv_colors;

#[cfg(all(windows, any(feature = "wgpu", feature = "dx12")))]
pub(crate) use card_frames::part_of;
#[cfg(windows)]
pub use card_frames::{
  CardCrop, CardFrame, CardFrames, CardFramesWay, CardLease, CardSurface, card_frames_adapter, card_frames_nv12,
  set_card_frames_adapter, set_card_frames_nv12,
};
#[cfg(feature = "image")]
pub use decoded::{
  DEFAULT_BUDGET_BYTES, DecodedImages, ImageDecodeError, ImageKey, ImageLoadState, ImageSizeCap, ImageSource,
  decode_image, decoded_images, wait_for_decoded_images,
};
#[cfg(windows)]
pub(crate) use image_data::FrameWakers;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use image_data::{
  CvPixelBufferFrames, MacosCvPixelBuffer, MacosCvPixelBufferNv12Image, cv_pixel_buffer_frames_drawn,
  set_cv_pixel_buffer_frames_drawn,
};
pub use image_data::{ImageData, ImageKind, ImagePixelFormat, NativeImageBackend, NativeImageData, StreamingImage};
pub(crate) use render::ImageCmd;
#[cfg(all(windows, any(feature = "wgpu", feature = "dx12")))]
pub(crate) use shared_frames::SharedFramesState;
#[cfg(all(windows, any(feature = "wgpu", feature = "dx12")))]
pub use shared_frames::{SharedFrame, SharedFrames};
#[cfg(all(any(target_os = "macos", target_os = "ios"), feature = "wgpu"))]
pub use shared_frames_apple::{SharedFrame, SharedFrames};
#[cfg(feature = "wgpu")]
pub use wgpu_external::{WgpuExternalImageSlot, WgpuTextureError};
#[cfg(feature = "wgpu")]
pub(crate) use wgpu_external::{
  WgpuExternalImageSnapshot, WgpuExternalImageState, WgpuExternalImageWeak, for_device, next_in_order,
};
pub use yuv_colors::{YuvColors, YuvMatrix};
