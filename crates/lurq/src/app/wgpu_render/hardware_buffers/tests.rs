// A frame in a buffer of the system's (`AHardwareBuffer`), written by the processor as a decoder writes it, read by
// the renderer's pass and compared with what the formula of its colors gives. They need Vulkan and nothing of a
// window's: built for Android and run as a program of its own.

use std::{
  ffi::c_void,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
};

use super::{
  super::leases::Leases, Picture, Reader, announce, card::readable, device::takes_hardware_buffers,
  picture::MAX_CONVERTERS_UNUSED,
};
use crate::images::{
  CardCrop, CardFramesWay, HardwareBuffer, HardwareBufferFrame, HardwareBufferFrames, NativeImageData, YuvColors,
  YuvMatrix, hardware_buffer_frames_drawn,
};

#[repr(C)]
struct Described {
  width: u32,
  height: u32,
  layers: u32,
  format: u32,
  usage: u64,
  stride: u32,
  reserved: u32,
  reserved_too: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Plane {
  data: *mut u8,
  pixel_stride: u32,
  row_stride: u32,
}

#[repr(C)]
struct Planes {
  count: u32,
  planes: [Plane; 4],
}

#[link(name = "nativewindow")]
unsafe extern "C" {
  fn AHardwareBuffer_allocate(described: *const Described, buffer: *mut *mut c_void) -> i32;
  fn AHardwareBuffer_release(buffer: *mut c_void);
  fn AHardwareBuffer_lockPlanes(
    buffer: *mut c_void,
    usage: u64,
    fence: i32,
    part: *const c_void,
    planes: *mut Planes,
  ) -> i32;
  fn AHardwareBuffer_unlock(buffer: *mut c_void, fence: *mut i32) -> i32;
}

const RGBA: u32 = 1;
const GRAY_AND_COLOR: u32 = 0x23;
const WRITTEN_BY_THE_PROCESSOR: u64 = 3 << 4;
const READ_BY_THE_CARD: u64 = 1 << 8;
const PROTECTED: u64 = 1 << 14;

fn allocated(format: u32, width: u32, height: u32) -> HardwareBuffer {
  allocated_for(WRITTEN_BY_THE_PROCESSOR | READ_BY_THE_CARD, 1, format, (width, height))
    .unwrap_or_else(|| panic!("a buffer of the format {format}"))
}

/// `None` where the system has no such buffer to give.
fn allocated_for(usage: u64, layers: u32, format: u32, (width, height): (u32, u32)) -> Option<HardwareBuffer> {
  let described = Described {
    width,
    height,
    layers,
    format,
    usage,
    stride: 0,
    reserved: 0,
    reserved_too: 0,
  };
  let mut buffer = std::ptr::null_mut();
  unsafe {
    if AHardwareBuffer_allocate(&described, &mut buffer) != 0 {
      return None;
    }
    let held = HardwareBuffer::retain(buffer);
    AHardwareBuffer_release(buffer);
    Some(held)
  }
}

/// How large the squares of one color are: a pixel in the middle of one has nothing of its neighbours in it, however
/// the card mixes the samples of color.
const SQUARE: u32 = 16;

/// The gray and the two of color of the square at `x`, `y`, in the frame `seed`.
fn sample(x: u32, y: u32, seed: u32) -> [u8; 3] {
  let at = (x / SQUARE) * 5 + (y / SQUARE) * 11 + seed;
  let within = |value: u32, from: u32, to: u32| (from + value % (to - from)) as u8;
  [
    within(at * 37, 30, 220),
    within(at * 23, 70, 186),
    within(at * 41, 70, 186),
  ]
}

/// Writes the frame `seed` over the part `crop` of `buffer`, and what is no part of the picture around it.
fn write(buffer: &HardwareBuffer, crop: CardCrop, seed: u32) {
  let (width, height) = buffer.size();
  let mut planes = Planes {
    count: 0,
    planes: [Plane {
      data: std::ptr::null_mut(),
      pixel_stride: 0,
      row_stride: 0,
    }; 4],
  };
  unsafe {
    let part = std::ptr::null();
    let locked = AHardwareBuffer_lockPlanes(buffer.as_ptr(), WRITTEN_BY_THE_PROCESSOR, -1, part, &mut planes);
    assert_eq!((locked, planes.count), (0, 3), "the buffer is written by the processor");
    let value = |x: u32, y: u32, plane: usize| {
      let inside = x >= crop.left && x < crop.left + crop.width && y >= crop.top && y < crop.top + crop.height;
      if inside {
        sample(x - crop.left, y - crop.top, seed)[plane]
      } else {
        // A green no square has.
        [150, 20, 20][plane]
      }
    };
    for (index, plane) in planes.planes.iter().take(3).enumerate() {
      let step = if index == 0 { 1 } else { 2 };
      for y in (0..height).step_by(step) {
        for x in (0..width).step_by(step) {
          let (row, column) = (y as usize / step, x as usize / step);
          let at = row * plane.row_stride as usize + column * plane.pixel_stride as usize;
          plane.data.add(at).write(value(x, y, index));
        }
      }
    }
    assert_eq!(AHardwareBuffer_unlock(buffer.as_ptr(), std::ptr::null_mut()), 0);
  }
}

/// What `sample` is in red, green and blue: the formula of `shaders/yuv.wgsl`, in the standards' own numbers.
fn formula([gray, blue, red]: [u8; 3], colors: YuvColors) -> [u8; 3] {
  let (kr, kb) = match colors.matrix {
    YuvMatrix::Bt709 => (0.2126, 0.0722),
    YuvMatrix::Bt601 => (0.299, 0.114),
    YuvMatrix::Bt2020 => (0.2627, 0.0593),
  };
  let (gray, blue, red) = (f64::from(gray), f64::from(blue) - 128.0, f64::from(red) - 128.0);
  let (y, cb, cr) = if colors.full_range {
    (gray / 255.0, blue / 255.0, red / 255.0)
  } else {
    ((gray - 16.0) / 219.0, blue / 224.0, red / 224.0)
  };
  let r = y + 2.0 * (1.0 - kr) * cr;
  let b = y + 2.0 * (1.0 - kb) * cb;
  let g = (y - kr * r - kb * b) / (1.0 - kr - kb);
  [r, g, b].map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The renderer's side of a frame: a device as the renderer asks for it, and what it reads buffers with.
struct Bench {
  device: wgpu::Device,
  queue: wgpu::Queue,
  reader: Option<Reader>,
  leases: Leases,
}

impl Bench {
  /// `None` where the machine's Vulkan does not take the buffers: the emulator's does.
  fn new() -> Option<Self> {
    // Without the names wgpu gives its objects in a build for debugging: the emulator's driver ends the program with
    // a segmentation fault at the first of them, on any device of wgpu's.
    let instance = super::super::new_instance_with(wgpu::Backends::VULKAN, wgpu::InstanceFlags::empty());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let desc = super::super::device_descriptor(&adapter, wgpu::Features::empty(), &wgpu::Limits::default());
    let (device, queue) = pollster::block_on(super::super::device_request::device_of(&adapter, &desc)).ok()?;
    if !takes_hardware_buffers(&device) {
      eprintln!("skipped: {} does not take hardware buffers", adapter.get_info().name);
      return None;
    }
    device.on_uncaptured_error(Arc::new(|error| panic!("{error}")));
    let reader = Reader::new(&device);
    assert!(reader.is_some());
    Some(Self {
      device,
      queue,
      reader,
      leases: Leases::default(),
    })
  }

  /// One of the renderer's frames, as far as `picture` goes: whether its texture is another one.
  fn frame(&mut self, picture: &mut Picture) -> bool {
    let device = &self.device;
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: None,
      entries: &[],
    });
    let mut reads = None;
    let anew = picture.read(self.reader.as_mut(), &mut reads, |_| {
      device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[],
      })
    });
    if let Some(reads) = reads {
      self.queue.submit([reads.finish()]);
    }
    self.leases.let_go_after(&self.queue);
    anew
  }

  fn wait(&self) {
    self
      .device
      .poll(wgpu::PollType::wait_indefinitely())
      .expect("the card is done");
  }

  /// The pixels of what `picture` draws, read as the renderer's shader reads them.
  fn pixels(&self, picture: &Picture) -> Option<(u32, u32, Vec<u8>)> {
    let (_, view) = picture.drawn()?;
    let size = view.texture().size();
    let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
      label: None,
      source: wgpu::ShaderSource::Wgsl(
        "@group(0) @binding(0) var picture: texture_2d<f32>;
         @vertex fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
           var corners = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
           return vec4(corners[index], 0.0, 1.0);
         }
         @fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
           return textureLoad(picture, vec2<i32>(at.xy), 0);
         }"
        .into(),
      ),
    });
    let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: None,
      layout: None,
      vertex: wgpu::VertexState {
        module: &shader,
        entry_point: Some("vs"),
        buffers: &[],
        compilation_options: Default::default(),
      },
      fragment: Some(wgpu::FragmentState {
        module: &shader,
        entry_point: Some("fs"),
        targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
        compilation_options: Default::default(),
      }),
      primitive: Default::default(),
      depth_stencil: None,
      multisample: Default::default(),
      multiview_mask: None,
      cache: None,
    });
    let bound = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: None,
      layout: &pipeline.get_bind_group_layout(0),
      entries: &[wgpu::BindGroupEntry {
        binding: 0,
        resource: wgpu::BindingResource::TextureView(view),
      }],
    });
    let target = self.device.create_texture(&wgpu::TextureDescriptor {
      label: None,
      size,
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: wgpu::TextureFormat::Rgba8Unorm,
      usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
      view_formats: &[],
      texture_binding_view_dimension: None,
    });
    let row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let read = self.device.create_buffer(&wgpu::BufferDescriptor {
      label: None,
      size: u64::from(row * size.height),
      usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
      mapped_at_creation: false,
    });
    let mut encoder = self.device.create_command_encoder(&Default::default());
    {
      let view = target.create_view(&Default::default());
      let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
          view: &view,
          depth_slice: None,
          resolve_target: None,
          ops: wgpu::Operations::default(),
        })],
        ..Default::default()
      });
      pass.set_pipeline(&pipeline);
      pass.set_bind_group(0, &bound, &[]);
      pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
      target.as_image_copy(),
      wgpu::TexelCopyBufferInfo {
        buffer: &read,
        layout: wgpu::TexelCopyBufferLayout {
          offset: 0,
          bytes_per_row: Some(row),
          rows_per_image: None,
        },
      },
      size,
    );
    self.queue.submit([encoder.finish()]);
    read
      .slice(..)
      .map_async(wgpu::MapMode::Read, |mapped| mapped.expect("the pixels are read"));
    self.wait();
    let mapped = read.slice(..).get_mapped_range().expect("the pixels are read");
    let rows = mapped
      .chunks(row as usize)
      .flat_map(|line| &line[..size.width as usize * 4]);
    Some((size.width, size.height, rows.copied().collect()))
  }

  /// Compares what `picture` draws with the frame `seed` of `colors`, square by square.
  fn assert_drawn(&self, picture: &Picture, (width, height): (u32, u32), seed: u32, colors: YuvColors) {
    let (wide, high, pixels) = self.pixels(picture).expect("the picture is drawn");
    assert_eq!((wide, high), (width, height));
    let mut furthest = 0;
    for y in (SQUARE / 2..height).step_by(SQUARE as usize) {
      for x in (SQUARE / 2..width).step_by(SQUARE as usize) {
        let at = ((y * width + x) * 4) as usize;
        let wanted = formula(sample(x, y, seed), colors);
        for (value, wanted) in pixels[at..at + 3].iter().zip(wanted) {
          furthest = furthest.max(value.abs_diff(wanted));
        }
        assert!(
          furthest <= 2,
          "{colors:?} at {x},{y}: {:?}, not {wanted:?}",
          &pixels[at..at + 4]
        );
        assert_eq!(pixels[at + 3], 255);
      }
    }
    // The edges of the picture have nothing of what is around it in its buffer.
    for (x, y) in [(0, 0), (width - 1, 0), (0, height - 1), (width - 1, height - 1)] {
      let at = ((y * width + x) * 4) as usize;
      let wanted = formula(sample(x, y, seed), colors);
      let far = pixels[at..at + 3]
        .iter()
        .zip(wanted)
        .any(|(value, wanted)| value.abs_diff(wanted) > 2);
      assert!(
        !far,
        "{colors:?} at the corner {x},{y}: {:?}, not {wanted:?}",
        &pixels[at..at + 4]
      );
    }
    eprintln!("{colors:?}: no further than {furthest} from the formula");
  }
}

fn whole(width: u32, height: u32) -> CardCrop {
  CardCrop {
    left: 0,
    top: 0,
    width,
    height,
  }
}

/// Counts how many of a decoder's frames were given back.
#[derive(Clone, Default)]
struct Returned(Arc<AtomicUsize>);

struct Lease(Returned);

impl Drop for Lease {
  fn drop(&mut self) {
    self.0.0.fetch_add(1, Ordering::AcqRel);
  }
}

impl Returned {
  fn count(&self) -> usize {
    self.0.load(Ordering::Acquire)
  }
}

#[test]
fn a_frame_has_the_colors_its_decoder_says() {
  let Some(mut bench) = Bench::new() else { return };
  announce(&bench.device);
  assert!(hardware_buffer_frames_drawn());
  let (width, height) = (320, 192);
  let buffer = allocated(GRAY_AND_COLOR, width, height);
  let frames = HardwareBufferFrames::new();
  let mut picture = Picture::new(&frames, (width, height), &bench.leases);
  assert!(!bench.frame(&mut picture), "no frame was shown yet");
  assert!(picture.drawn().is_none());
  let mut seed = 0;
  for matrix in [YuvMatrix::Bt709, YuvMatrix::Bt601, YuvMatrix::Bt2020] {
    for full_range in [false, true] {
      let colors = YuvColors { matrix, full_range };
      seed += 1;
      write(&buffer, whole(width, height), seed);
      frames.show(HardwareBufferFrame::of(buffer.clone()).colors(colors));
      bench.frame(&mut picture);
      assert_eq!(frames.way(), Some(CardFramesWay::Card));
      bench.assert_drawn(&picture, (width, height), seed, colors);
    }
  }
}

/// The image of a decoder's frames is another version with each of them, and wakes the windows that draw it. Its
/// texture holds bytes encoded as a screen's are, which the shader of pictures is told: without that a frame was
/// lighter than the same one in two planes.
#[test]
fn an_image_of_frames_is_drawn_again_with_each() {
  let frames = HardwareBufferFrames::new();
  let native = NativeImageData::from_hardware_buffer_frames(64, 64, frames.clone());
  let woken = Arc::new(AtomicUsize::new(0));
  let wake: Arc<dyn Fn() + Send + Sync> = Arc::new({
    let woken = woken.clone();
    move || {
      woken.fetch_add(1, Ordering::AcqRel);
    }
  });
  native.frame_wakers().expect("the windows are woken").attach(1, &wake);
  let before = native.version();
  frames.show(HardwareBufferFrame::of(allocated(GRAY_AND_COLOR, 64, 64)));
  assert_ne!(native.version(), before);
  assert_eq!(woken.load(Ordering::Acquire), 1);
  assert_eq!(super::super::canvas_image_flag(&Some(native)), 1.0);
}

/// A decoder's buffer is larger than its picture, and the picture may begin anywhere in it.
#[test]
fn nothing_but_the_picture_is_drawn() {
  let Some(mut bench) = Bench::new() else { return };
  let buffer = allocated(GRAY_AND_COLOR, 352, 240);
  let frames = HardwareBufferFrames::new();
  let mut picture = Picture::new(&frames, (320, 176), &bench.leases);
  write(&buffer, whole(320, 176), 3);
  frames.show(HardwareBufferFrame::of(buffer.clone()));
  assert!(bench.frame(&mut picture));
  bench.assert_drawn(&picture, (320, 176), 3, YuvColors::BT709);

  let crop = CardCrop {
    left: 16,
    top: 32,
    width: 256,
    height: 144,
  };
  write(&buffer, crop, 4);
  frames.show(HardwareBufferFrame::of(buffer.clone()).crop(crop));
  assert!(
    bench.frame(&mut picture),
    "the picture has another size, and its texture"
  );
  bench.assert_drawn(&picture, (256, 144), 4, YuvColors::BT709);
}

/// The buffers of a decoder come round and round. Each frame is the one that is drawn, each buffer is given back
/// when the card has read it, and what is made for the first frames serves all of them.
#[test]
fn a_decoders_buffers_come_round() {
  let Some(mut bench) = Bench::new() else { return };
  let (width, height) = (160, 96);
  let buffers = [(); 4].map(|()| allocated(GRAY_AND_COLOR, width, height));
  let returned = Returned::default();
  let frames = HardwareBufferFrames::new();
  let mut picture = Picture::new(&frames, (width, height), &bench.leases);
  for seed in 0..24_u32 {
    let buffer = &buffers[seed as usize % buffers.len()];
    write(buffer, whole(width, height), seed);
    frames.show(HardwareBufferFrame::of(buffer.clone()).lease(Lease(returned.clone())));
    assert_eq!(
      bench.frame(&mut picture),
      seed == 0,
      "one texture for all frames, frame {seed}"
    );
    assert!(!bench.frame(&mut picture), "the same frame is not read again");
    bench.assert_drawn(&picture, (width, height), seed, YuvColors::BT709);
    // The one that is shown is not given back: another window may read it yet.
    assert_eq!(returned.count(), seed as usize, "frame {seed}");
  }
  assert_eq!(bench.reader.as_ref().map(Reader::converters), Some(1));
  drop(picture);
  drop(frames);
  bench.leases.let_go_after(&bench.queue);
  bench.wait();
  assert_eq!(returned.count(), 24);
}

/// An hour of streams that come and go in every size and color: what was opened for one that is gone is let go of,
/// and nothing that was made for them is left when the last has gone.
#[test]
fn nothing_is_left_of_streams_that_are_gone() {
  let Some(mut bench) = Bench::new() else { return };
  let returned = Returned::default();
  let held = |bench: &Bench| bench.reader.as_ref().map(Reader::holders).expect("a reader");
  let before = held(&bench);
  let mut most = 0;
  for stream in 0..40_u32 {
    let colors = YuvColors {
      matrix: [YuvMatrix::Bt709, YuvMatrix::Bt601, YuvMatrix::Bt2020][stream as usize % 3],
      full_range: stream % 2 == 1,
    };
    let (width, height) = (64 + 32 * (stream % 5), 64 + 16 * (stream % 3));
    let frames = HardwareBufferFrames::new();
    let mut picture = Picture::new(&frames, (width, height), &bench.leases);
    // The decoder is made anew in the middle of the stream, with buffers of another size.
    for decoder in 0..2 {
      let (width, height) = (width + 32 * decoder, height);
      let buffers = [(); 3].map(|()| allocated(GRAY_AND_COLOR, width, height));
      for frame in 0..6_u32 {
        let buffer = &buffers[frame as usize % buffers.len()];
        let crop = whole(width, height);
        write(buffer, crop, frame);
        let shown = HardwareBufferFrame::of(buffer.clone()).crop(crop).colors(colors);
        frames.show(shown.lease(Lease(returned.clone())));
        bench.frame(&mut picture);
      }
      bench.wait();
      most = most.max(held(&bench));
    }
    drop(picture);
  }
  bench.leases.let_go_after(&bench.queue);
  bench.wait();
  assert_eq!(returned.count(), 40 * 2 * 6);
  let after = held(&bench);
  let converters = bench.reader.as_ref().map(Reader::converters).expect("a reader");
  eprintln!("{before} objects at first, {most} at most, {after} at last, {converters} conversions kept");
  // Those that are kept unused, and that of the stream that was opened last.
  assert!(
    converters <= MAX_CONVERTERS_UNUSED + 1,
    "{converters} conversions are kept"
  );
  // A conversion is five objects of the card's. What an opened buffer and a texture are is all gone.
  assert_eq!(after, before + converters * 5);
  // Three buffers of two decoders at the most, of four objects each, a texture's two and five conversions.
  assert!(most <= before + 6 * 4 + 2 * 2 + 5 * 5, "{most} objects at once");
}

/// Vulkan is asked nothing of a buffer its rules leave out, whatever a system gives.
#[test]
fn a_buffer_is_read_only_when_it_is_one_open_picture_a_shader_may_read() {
  let decoder = WRITTEN_BY_THE_PROCESSOR | READ_BY_THE_CARD;
  assert_eq!(readable(decoder, 1), Ok(()));
  for (usage, layers, named) in [
    (WRITTEN_BY_THE_PROCESSOR, 1, "GPU_SAMPLED_IMAGE"),
    (decoder | PROTECTED, 1, "PROTECTED_CONTENT"),
    (decoder, 2, "2 layers"),
    (decoder, 0, "0 layers"),
  ] {
    let refused = readable(usage, layers).expect_err(named);
    assert!(refused.contains(named), "{refused}");
  }
}

/// A buffer of red, green and blue is no frame of gray and color, a part outside the buffer no part of it, and one
/// that no shader may read, is protected or has two layers is not handed to Vulkan: nothing is drawn, the app is
/// told, and the next frame that can be drawn is.
#[test]
fn what_cannot_be_read_draws_nothing_and_is_told() {
  let Some(mut bench) = Bench::new() else { return };
  let (width, height) = (160, 96);
  let good = allocated(GRAY_AND_COLOR, width, height);
  write(&good, whole(width, height), 9);
  let returned = Returned::default();
  let frames = HardwareBufferFrames::new();
  let mut picture = Picture::new(&frames, (width, height), &bench.leases);
  let mut wrong = vec![
    HardwareBufferFrame::of(allocated(RGBA, width, height)),
    HardwareBufferFrame::of(good.clone()).crop(whole(width, height + 2)),
  ];
  let read = WRITTEN_BY_THE_PROCESSOR | READ_BY_THE_CARD;
  for (what, usage, layers) in [
    ("no shader may read", WRITTEN_BY_THE_PROCESSOR, 1),
    ("is protected", READ_BY_THE_CARD | PROTECTED, 1),
    ("has two layers", read, 2),
  ] {
    // Not every system has each of them to give.
    let Some(buffer) = allocated_for(usage, layers, GRAY_AND_COLOR, (width, height)) else {
      eprintln!("no buffer here that {what}");
      continue;
    };
    assert_eq!((buffer.usage() & usage, buffer.layers()), (usage, layers));
    wrong.push(HardwareBufferFrame::of(buffer));
  }
  let shown = wrong.len();
  for wrong in wrong {
    frames.show(wrong.lease(Lease(returned.clone())));
    bench.frame(&mut picture);
    assert_eq!(frames.way(), Some(CardFramesWay::Nowhere));
    assert!(picture.drawn().is_none());

    frames.show(HardwareBufferFrame::of(good.clone()));
    bench.frame(&mut picture);
    assert_eq!(frames.way(), Some(CardFramesWay::Card));
    bench.assert_drawn(&picture, (width, height), 9, YuvColors::BT709);
  }
  assert_eq!(returned.count(), shown, "a frame that is not drawn is given back too");

  // A device that does not take the buffers, as one the app gave.
  let mut picture = Picture::new(&frames, (width, height), &bench.leases);
  bench.reader = None;
  bench.frame(&mut picture);
  assert_eq!(frames.way(), Some(CardFramesWay::Nowhere));
}
