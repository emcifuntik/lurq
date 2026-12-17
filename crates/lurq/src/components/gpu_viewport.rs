#[cfg(any(
  all(windows, any(feature = "wgpu", feature = "dx12")),
  all(any(target_os = "macos", target_os = "ios"), feature = "wgpu")
))]
use crate::images::SharedFrames;
#[cfg(feature = "wgpu")]
use crate::images::WgpuExternalImageSlot;
use crate::impl_into_node;

/// The size of a viewport given none, in logical pixels: a canvas's, lurq's and a browser's.
const DEFAULT_SIZE: (f32, f32) = (300.0, 150.0);

impl_into_node!(
  /// A box in the layout whose pixels the app draws itself, in one of two ways:
  ///
  /// - **With its own wgpu passes on lurq's device** ([`new`](Self::new)): it shows the texture view of a
  ///   `WgpuExternalImageSlot`, which the app's renderer, a `WgpuFrameExtension` given to the `WgpuRenderEngine`,
  ///   fills before each frame's UI pass, in the same frame. The renderer is written against lurq's wgpu
  ///   (`lurq::wgpu`).
  /// - **With a renderer of its own, of any version of wgpu or of none** ([`shared`](Self::shared)): it shows the
  ///   frames of `SharedFrames`, textures lurq makes of the box's size and shares by their handles, which the
  ///   renderer draws into on its own device, at its own pace, and shows. On Windows, macOS and iOS.
  ///
  /// lurq samples what is shown where the box is laid out, without a copy, under the box's radius, opacity, clips
  /// and transform.
  ///
  /// Standard node builders provide sizing, mouse/scroll handlers, keyboard focus, and drag capture; this
  /// component only supplies the zero-copy image. Given no size it is 300 by 150 logical pixels, as a
  /// [`Canvas`](crate::components::Canvas) is; given one side, the other is still the canvas's, for the app draws to
  /// whatever box it has and there is no picture's shape to keep. `.size(..)`, `.width(..)`, `.height(..)`,
  /// percentages and flex size it as any box.
  ///
  /// A slot's view is drawn by the `wgpu` renderer: lurq's DirectX 12 renderer cannot sample a wgpu texture, leaves
  /// the box empty and says so once in the log. Shared frames are drawn by both. The guide is
  /// `docs/src/content/docs/gpu-viewport.md`; `examples/gpu_viewport.rs` and `examples/shared_frames.rs` are whole
  /// apps.
  GpuViewport
);

impl GpuViewport {
  /// A viewport that shows `slot`'s view, stretched to its box. An empty slot draws nothing, and what is under
  /// the viewport shows through.
  #[cfg(feature = "wgpu")]
  pub fn new(slot: WgpuExternalImageSlot) -> Self {
    Self::showing(slot.image_data())
  }

  /// A viewport that shows the frames another renderer draws into `frames`: the frame shown last, stretched to its
  /// box. The textures given out are of the box's size in physical pixels, from the first frame of the window that
  /// draws it on. Before a frame is shown nothing is drawn, and what is under the viewport shows through. On Windows,
  /// macOS and iOS.
  #[cfg(any(
    all(windows, any(feature = "wgpu", feature = "dx12")),
    all(any(target_os = "macos", target_os = "ios"), feature = "wgpu")
  ))]
  pub fn shared(frames: &SharedFrames) -> Self {
    Self::showing(frames.image_data())
  }

  fn showing(image: crate::images::ImageData) -> Self {
    let mut node = crate::node::Node::image(image);
    let (width, height) = DEFAULT_SIZE;
    // The picture's size is not the box's: a slot's is one pixel square until a view is given and then its
    // texture's in physical pixels, and shared frames' says nothing.
    node.intrinsic_size = Some(crate::layout::Size::new(width, height));
    Self::from_node(node)
  }
}
