// Frames another renderer draws (`images::SharedFrames`), end to end: lurq makes the textures of the box's size,
// a renderer on a device of its own opens one by its handle, clears it to a color, signals the shared fence and
// shows it; lurq's renderer opens the frames as it opens a video's, draws the frame once the fence says it is
// written, and gives the texture back once its card has finished with it. The renderer is a device of wgpu of its
// own under Direct3D 12, as an engine of another version of wgpu is: it reaches the textures by their handles and
// nothing else. lurq draws them under Direct3D 12 and under Vulkan.

use std::time::{Duration, Instant};

use windows::Win32::{
  Foundation::HANDLE,
  Graphics::Direct3D12::{ID3D12Fence, ID3D12Resource},
};

use super::{card_copies, card_frames};
use crate::images::{CardFrames, SharedFrame, SharedFrames};

/// A device of Direct3D 12 on the card `card`, or on any where `card` is `None`, with its card.
fn device_on(card: Option<(u32, i32)>) -> Option<(wgpu::Device, wgpu::Queue, (u32, i32))> {
  let instance = wgpu::Instance::new(super::instance_descriptor(
    wgpu::Backends::DX12,
    wgpu::InstanceFlags::from_build_config(),
  ));
  pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12))
    .into_iter()
    .find_map(|adapter| {
      let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
      // SAFETY: the card of wgpu's device is read.
      let luid = unsafe { device.as_hal::<wgpu::hal::api::Dx12>()?.raw_device().GetAdapterLuid() };
      let on = (luid.LowPart, luid.HighPart);
      card.is_none_or(|card| card == on).then_some((device, queue, on))
    })
}

/// The renderer that is not lurq's: a device of its own, which knows lurq's textures by their handles alone.
struct Renderer {
  device: wgpu::Device,
  queue: wgpu::Queue,
  signalled: u64,
  fence: Option<ID3D12Fence>,
}

impl Renderer {
  /// Clears `frame`'s texture to `color` (red, green, blue, of one each) and shows it once its queue has done so.
  fn clear(&mut self, frame: SharedFrame, color: [f64; 3]) {
    let value = self.clear_unsignalled(frame, color);
    self.signal(value);
  }

  /// Signals lurq's fence with `value` on this queue, after what was submitted before.
  fn signal(&self, value: u64) {
    let fence = self.fence.clone().expect("lurq's fence, opened");
    // SAFETY: the queue's own handle signals a fence of its device's.
    unsafe {
      self
        .queue
        .as_hal::<wgpu::hal::api::Dx12>()
        .expect("a queue of Direct3D 12")
        .as_raw()
        .Signal(&fence, value)
        .expect("the queue signals lurq's fence");
    }
  }

  /// As [`clear`](Self::clear), the frame shown with the next value of the fence, which is not signalled: the value.
  fn clear_unsignalled(&mut self, frame: SharedFrame, color: [f64; 3]) -> u64 {
    let (width, height) = frame.size();
    let size = wgpu::Extent3d {
      width,
      height,
      depth_or_array_layers: 1,
    };
    // SAFETY: the handles are of a shared texture of this format and size and of a shared fence, which lurq keeps
    // open, opened on this device's card.
    let (texture, fence) = unsafe {
      let hal = self
        .device
        .as_hal::<wgpu::hal::api::Dx12>()
        .expect("a device of Direct3D 12");
      let mut resource: Option<ID3D12Resource> = None;
      hal
        .raw_device()
        .OpenSharedHandle(HANDLE(frame.handle() as _), &mut resource)
        .expect("Direct3D 12 opens lurq's texture");
      let mut fence: Option<ID3D12Fence> = None;
      hal
        .raw_device()
        .OpenSharedHandle(HANDLE(frame.fence() as _), &mut fence)
        .expect("Direct3D 12 opens lurq's fence");
      let raw = wgpu::hal::dx12::Device::texture_from_raw(
        resource.unwrap(),
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureDimension::D2,
        size,
        1,
        1,
        None,
      );
      drop(hal);
      let texture = self.device.create_texture_from_hal::<wgpu::hal::api::Dx12>(
        raw,
        &wgpu::TextureDescriptor {
          label: Some("lurq's shared texture"),
          size,
          mip_level_count: 1,
          sample_count: 1,
          dimension: wgpu::TextureDimension::D2,
          format: wgpu::TextureFormat::Bgra8Unorm,
          usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
          view_formats: &[],
          texture_binding_view_dimension: None,
        },
        wgpu::TextureUses::UNINITIALIZED,
        false,
      );
      (texture, fence.unwrap())
    };
    let view = texture.create_view(&Default::default());
    let mut encoder = self.device.create_command_encoder(&Default::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
      label: None,
      color_attachments: &[Some(wgpu::RenderPassColorAttachment {
        view: &view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
          load: wgpu::LoadOp::Clear(wgpu::Color {
            r: color[0],
            g: color[1],
            b: color[2],
            a: 1.0,
          }),
          store: wgpu::StoreOp::Store,
        },
      })],
      ..Default::default()
    });
    self.queue.submit([encoder.finish()]);
    self.signalled += 1;
    self.fence = Some(fence);
    frame.present_at(self.signalled);
    self.signalled
  }
}

/// Waits, polling `device`, for at most five seconds, for `is` to hold; whether it came to.
fn comes(device: &wgpu::Device, mut is: impl FnMut() -> bool) -> bool {
  let started = Instant::now();
  loop {
    let _ = device.poll(wgpu::PollType::Poll);
    if is() {
      return true;
    }
    if started.elapsed() > Duration::from_secs(5) {
      return false;
    }
    std::thread::sleep(Duration::from_millis(2));
  }
}

/// The frames shown of `shared`, as the renderers find them in its picture.
fn shown_of(shared: &SharedFrames) -> Option<CardFrames> {
  shared
    .image_data()
    .native()
    .and_then(crate::images::NativeImageData::card_frames)
}

/// The bytes of a texture of four bytes a pixel, read back.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
  let (width, height) = (texture.width(), texture.height());
  let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
  let buffer = device.create_buffer(&wgpu::BufferDescriptor {
    label: None,
    size: u64::from(row * height),
    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    mapped_at_creation: false,
  });
  let mut encoder = device.create_command_encoder(&Default::default());
  encoder.copy_texture_to_buffer(
    texture.as_image_copy(),
    wgpu::TexelCopyBufferInfo {
      buffer: &buffer,
      layout: wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(row),
        rows_per_image: Some(height),
      },
    },
    wgpu::Extent3d {
      width,
      height,
      depth_or_array_layers: 1,
    },
  );
  queue.submit([encoder.finish()]);
  buffer
    .slice(..)
    .map_async(wgpu::MapMode::Read, |mapped| mapped.unwrap());
  device
    .poll(wgpu::PollType::wait_indefinitely())
    .expect("the card answers");
  let mapped = buffer.slice(..).get_mapped_range().expect("the buffer is mapped");
  mapped
    .chunks(row as usize)
    .flat_map(|line| line[..(width * 4) as usize].to_vec())
    .collect()
}

/// lurq's side, on `device`: the frames shown of `shared` opened as the renderer opens them, the frame drawn
/// once it is written, and its pixels with the size of its texture.
struct Lurq<'a> {
  device: &'a wgpu::Device,
  queue: &'a wgpu::Queue,
  leases: card_frames::Leases,
  opened: Option<card_frames::Opened>,
}

impl Lurq<'_> {
  /// Opens the frames shown now where they are another set than the one opened, and takes the newest frame that
  /// is written. Where the frames are opened on the card, as they are to be.
  fn pick(&mut self, shared: &SharedFrames) {
    let Some(frames) = shown_of(shared) else {
      return;
    };
    if !self.opened.as_ref().is_some_and(|opened| opened.is_of(&frames, (1, 1))) {
      let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[],
      });
      let mut readers = card_copies::Readers::default();
      self.opened = Some(card_frames::Opened::open(
        self.device,
        &frames,
        (1, 1),
        &self.leases,
        &mut readers,
        |_, _| {
          self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[],
          })
        },
      ));
      assert_eq!(
        frames.way(),
        Some(crate::images::CardFramesWay::Card),
        "lurq's device opens the shared textures where they are"
      );
    }
    if let Some(opened) = &mut self.opened {
      opened.pick(self.queue);
    }
  }

  /// The pixels of the frame drawn now, and the size of its texture.
  fn drawn(&self) -> Option<(Vec<u8>, (u32, u32))> {
    let (_, slot) = self.opened.as_ref()?.drawn()?;
    Some((read(self.device, self.queue, &slot.textures[0]), slot.size))
  }

  /// Waits for a frame whose every pixel is `pixel` to be drawn; its texture's size.
  fn shows(&mut self, shared: &SharedFrames, pixel: [u8; 4]) -> Option<(u32, u32)> {
    let device = self.device;
    let mut size = None;
    comes(device, || {
      self.pick(shared);
      match self.drawn() {
        Some((pixels, at)) if pixels.chunks(4).all(|drawn| drawn == pixel) => {
          size = Some(at);
          true
        }
        _ => false,
      }
    });
    size
  }
}

/// What a renderer of its own and lurq's device on `lurq_device` do with shared frames: the whole of it, run under
/// each of lurq's backends.
fn frames_of_another_renderer_are_drawn_by(lurq_device: &wgpu::Device, lurq_queue: &wgpu::Queue, card: (u32, i32)) {
  let Some((device, queue, _)) = device_on(Some(card)) else {
    eprintln!("skipped: no device of Direct3D 12 on the card lurq draws on");
    return;
  };
  let mut renderer = Renderer {
    device,
    queue,
    signalled: 0,
    fence: None,
  };
  let mut lurq = Lurq {
    device: lurq_device,
    queue: lurq_queue,
    leases: card_frames::Leases::default(),
    opened: None,
  };
  let shared = SharedFrames::with_textures(2);
  let native = shared.image_data().native().cloned().expect("the frames' picture");

  // No window has drawn the box: there is no size, and nothing is given out.
  assert_eq!(shared.size(), None);
  assert!(shared.acquire().is_none());
  assert!(shown_of(&shared).is_none());

  // A window draws it 64.4 by 32 physical pixels large: textures of 65 by 32 are given out, two of them.
  native.drawn_in(64.4, 32.0);
  assert_eq!(shared.size(), Some((65, 32)));
  let first = shared.acquire().expect("a texture of the box's size");
  let second = shared.acquire().expect("the second texture");
  assert!(shared.acquire().is_none(), "both are out");
  assert_eq!((first.size(), first.set(), second.set()), ((65, 32), 1, 1));
  assert_ne!(first.index(), second.index());
  assert_eq!(first.adapter(), card);
  // One given out and not shown comes back.
  drop(second);
  let second = shared.acquire().expect("the texture not shown is given out again");

  // Drawn by the renderer, shown once its queue has signalled the fence, and drawn by lurq: blue, green and red of
  // the texture as they were cleared.
  renderer.clear(first, [0.2, 0.4, 0.6]);
  assert_eq!(
    lurq.shows(&shared, [153, 102, 51, 255]),
    Some((65, 32)),
    "the first frame is never drawn as it was cleared"
  );
  let version = native.version();
  renderer.clear(second, [1.0, 0.0, 0.0]);
  assert_eq!(lurq.shows(&shared, [0, 0, 255, 255]), Some((65, 32)));
  assert!(native.version() > version, "a frame shown is another picture");

  // The first texture comes back once lurq's card has done the work that drew it, and not before.
  assert!(shared.acquire().is_none(), "lurq has not let the first go");
  lurq.leases.let_go_after(lurq_queue);
  let mut third = None;
  assert!(
    comes(lurq_device, || {
      third = shared.acquire();
      third.is_some()
    }),
    "the first texture is never given back"
  );
  drop(third);

  // The box is resized: the next texture is of a new set of the new size, and the frame before stays drawn until
  // one of the new set is shown and written. Shown before its queue has signalled the fence, the new frame is not
  // drawn, and the box is not left with nothing in it: lurq draws the frame before, and its window looks again at
  // each refresh until the fence says the new one is written.
  let before = shown_of(&shared).expect("frames are shown");
  native.drawn_in(40.0, 20.0);
  let resized = shared.acquire().expect("a texture of the new size");
  assert_eq!((resized.size(), resized.set()), ((40, 20), 2));
  assert!(shown_of(&shared).is_some_and(|shown| shown.same(&before)));
  let value = renderer.clear_unsignalled(resized, [0.0, 1.0, 0.0]);
  for _ in 0..20 {
    lurq.pick(&shared);
    std::thread::sleep(Duration::from_millis(5));
  }
  assert!(
    shown_of(&shared).is_some_and(|shown| shown.same(&before)),
    "a set whose frame is not written does not take the place of the one before"
  );
  let (pixels, size) = lurq.drawn().expect("the frame before is drawn still");
  assert_eq!(size, (65, 32));
  assert!(pixels.chunks(4).all(|pixel| pixel == [0, 0, 255, 255]));
  let image = shared.image_data();
  assert!(
    image.redraws_after(image.version()),
    "the window looks again while a frame waits for its fence"
  );
  renderer.signal(value);
  assert_eq!(lurq.shows(&shared, [0, 255, 0, 255]), Some((40, 20)));
  assert!(!shown_of(&shared).is_some_and(|shown| shown.same(&before)));
  assert!(
    !image.redraws_after(image.version()),
    "nothing waits once it is written"
  );
}

#[test]
fn a_renderer_of_its_own_draws_into_shared_textures_that_lurq_draws_under_direct3d_12() {
  // One test of frames on a card at a time: each says which card draws them for the whole program, and the
  // program's one instance among Vulkan is not asked for its cards while another test's device of it works.
  let _alone = crate::app::card_read::ON_THE_CARD.lock();
  let Some((device, queue, card)) = device_on(None) else {
    eprintln!("skipped: no device of Direct3D 12");
    return;
  };
  // What lurq's renderer says once it has its device: the card the textures are made on.
  assert!(card_frames::announce(&device));
  frames_of_another_renderer_are_drawn_by(&device, &queue, card);
}

#[test]
fn a_renderer_of_its_own_draws_into_shared_textures_that_lurq_draws_under_vulkan() {
  // One test of frames on a card at a time: each says which card draws them for the whole program, and the
  // program's one instance among Vulkan is not asked for its cards while another test's device of it works.
  let _alone = crate::app::card_read::ON_THE_CARD.lock();
  // The program's one instance among Vulkan: a second one beside it ends the program.
  let instance = super::new_instance(wgpu::Backends::VULKAN);
  let Some(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok() else {
    eprintln!("skipped: no card with Vulkan");
    return;
  };
  let Ok((device, queue)) = pollster::block_on(adapter.request_device(&super::device_descriptor(
    &adapter,
    wgpu::Features::empty(),
    &wgpu::Limits::default(),
  ))) else {
    eprintln!("skipped: no device of Vulkan");
    return;
  };
  if !card_frames::announce_vulkan(&device, &adapter) {
    eprintln!("skipped: this Vulkan takes no textures Direct3D shares");
    return;
  }
  let card = crate::images::card_frames_adapter().expect("the card Vulkan draws on");
  frames_of_another_renderer_are_drawn_by(&device, &queue, card);
}
