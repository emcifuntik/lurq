//! The frames of a video that stay on the graphics card, on Android (`images::HardwareBufferFrames`): what is in a
//! decoder's buffer drawn by a pass of Vulkan's into a texture of wgpu's, which is then an image as any other.
//!
//! The way of a buffer, and which part knows it:
//!
//! - [`device`]: the device wgpu draws with is made so that it can take such buffers;
//! - [`card`]: a buffer is opened as an image of Vulkan's, once, and read into a texture with the conversion of its
//!   format and colors;
//! - [`kept`]: which of the opened buffers are kept, and which part of one is the picture;
//! - [`picture`]: an image of a window's, whose newest frame is read when there is one.
//!
//! What a frame needed is let go of when the card has done the work that read it (`leases`).

mod kept;

#[cfg(target_os = "android")]
mod card;
#[cfg(target_os = "android")]
mod device;
#[cfg(target_os = "android")]
mod picture;
#[cfg(all(test, target_os = "android"))]
mod tests;

#[cfg(target_os = "android")]
pub(super) use {
  device::{announce, request},
  picture::{Picture, Reader, of},
};
