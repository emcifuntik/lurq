// A frame that stays on the graphics card, end to end: a real clip is decoded on the card, copied there, opened
// on wgpu's own device by the renderer's code, drawn, and read back; what is read is the frame the same decoder
// gives through memory, sample for sample.
//
// And the frames of a decoder that is not lurq's: a Direct3D 11 device of this test's stands for one. It keeps
// textures of each kind, writes them, signals its fence, and is given each texture back once the card has
// finished with it.
//
// And the frames of a decoder on another card than the one that draws: they are copied through memory. The copy
// is run on one card, which every machine has, and then with the system's card of software as the one that
// draws, which opens nothing of the real card's.

use std::{
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  time::{Duration, Instant},
};

use windows::{
  Win32::{
    Foundation::{HMODULE, LUID},
    Graphics::{
      Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1},
      Direct3D11::{
        D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_FENCE_FLAG_SHARED, D3D11_QUERY_DESC,
        D3D11_QUERY_EVENT, D3D11_RESOURCE_MISC_SHARED, D3D11_RESOURCE_MISC_SHARED_NTHANDLE, D3D11_SDK_VERSION,
        D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11CreateDevice, ID3D11Device, ID3D11Device5, ID3D11DeviceContext,
        ID3D11DeviceContext4, ID3D11Fence, ID3D11Texture2D,
      },
      Dxgi::{
        Common::{
          DXGI_FORMAT, DXGI_FORMAT_NV12, DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
          DXGI_SAMPLE_DESC,
        },
        CreateDXGIFactory1, DXGI_SHARED_RESOURCE_READ, IDXGIAdapter, IDXGIFactory4, IDXGIResource1,
      },
    },
  },
  core::{Interface, PCWSTR},
};

use super::{card_copies, card_frames};
use crate::{
  app::card_read::ON_THE_CARD,
  images::{
    CardCrop, CardFrame, CardFrames, CardFramesWay, CardSurface, ImageData, ImagePixelFormat, NativeImageBackend,
    NativeImageData,
  },
  media::Media,
  resources::{Loader, Source},
};

fn clip() -> std::path::PathBuf {
  std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../gallery/assets/media/sample.mp4")
}

/// A device on Direct3D 12 with NV12 textures, as the engine asks for one; `None` where the card has none.
fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
  let instance = wgpu::Instance::new(super::instance_descriptor(
    wgpu::Backends::DX12,
    wgpu::InstanceFlags::from_build_config(),
  ));
  let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
  let found = pollster::block_on(adapter.request_device(&super::device_descriptor(
    &adapter,
    wgpu::Features::empty(),
    &wgpu::Limits::default(),
  )))
  .ok()?;
  found
    .0
    .features()
    .contains(wgpu::Features::TEXTURE_FORMAT_NV12)
    .then_some(found)
}

/// The clip, opened and silenced, paused at its start.
fn opened() -> Media {
  let media = Media::open(&Loader::new(), &Source::file(clip()));
  media.set_muted(true);
  media
}

/// The image `media` gives once its first frame is shown, in frames of the card (`on_card`) or of memory.
fn first_frame(media: &Media, on_card: bool) -> ImageData {
  let started = Instant::now();
  loop {
    assert!(
      started.elapsed() < Duration::from_secs(15),
      "no first frame: {:?}",
      media.state()
    );
    if let Some(image) = media.frame() {
      let native = image.native().map(|native| native.backend());
      if on_card && native == Some(NativeImageBackend::CardFrames) {
        return image;
      }
      // Memory's image is there from the start, black: its first frame is a later version of it.
      if !on_card && native.is_none() && image.version() > 0 {
        return image;
      }
    }
    assert_eq!(media.state().error, None);
    std::thread::sleep(Duration::from_millis(10));
  }
}

/// The frame `image` shows, of the card, drawn by the renderer's own code and read back.
fn drawn_from(device: &wgpu::Device, queue: &wgpu::Queue, image: &ImageData) -> Vec<u8> {
  let frames = image
    .native()
    .and_then(|native| native.payload::<CardFrames>())
    .expect("the frames of the card")
    .clone();
  let shown = frames.shown().expect("a frame is shown").surface();
  let (handle, _) = frames.surfaces()[shown].handles();
  let (texture, size) =
    card_frames::open(device, handle, &[wgpu::TextureFormat::NV12]).expect("the renderer's device opens the frame");
  assert_eq!(
    size,
    (image.width(), image.height()),
    "the media's texture is as large as its picture"
  );
  drawn(device, queue, &texture, image.width(), image.height())
}

/// How many pixels of `pixels` (a sample of gray and two of color each) are not `memory`'s frame, in gray and
/// in color, and the most one is off by.
fn differing(pixels: &[u8], memory: &[u8], wide: usize, high: usize) -> (usize, usize, u8) {
  let (mut gray, mut color, mut worst) = (0_usize, 0_usize, 0_u8);
  for y in 0..high {
    for x in 0..wide {
      let pixel = &pixels[(y * wide + x) * 4..][..4];
      let from = memory[y * wide + x];
      let at = wide * high + (y / 2) * wide + (x / 2) * 2;
      let (u, v) = (memory[at], memory[at + 1]);
      if pixel[0] != from {
        gray += 1;
        worst = worst.max(pixel[0].abs_diff(from));
      }
      if pixel[1] != u || pixel[2] != v {
        color += 1;
        worst = worst.max(pixel[1].abs_diff(u)).max(pixel[2].abs_diff(v));
      }
    }
  }
  (gray, color, worst)
}

/// Draws the two planes of `texture` into a target of its size, a sample of gray and its two of color in each
/// pixel, and reads the target back.
fn drawn(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, width: u32, height: u32) -> Vec<u8> {
  let (gray, color) = card_frames::planes(texture);
  super::planes_drawn::drawn(device, queue, &gray, &color, width, height)
}

#[test]
fn a_frame_decoded_and_drawn_on_the_card_is_the_frame_memory_gives() {
  let Some((device, queue)) = device() else {
    eprintln!("skipped: this card has no Direct3D 12 device with NV12 textures");
    return;
  };
  let _alone = ON_THE_CARD.lock();
  // Nothing draws on a card yet: the frame goes through memory, as it always did.
  crate::images::set_card_frames_adapter(None);
  let early = opened();
  let in_memory = first_frame(&early, false);
  let (width, height) = (in_memory.width(), in_memory.height());
  assert_eq!((width, height), (640, 360));
  let memory = in_memory.data_arc();
  assert_eq!(memory.len(), (width * height * 3 / 2) as usize);
  let (wide, high) = (width as usize, height as usize);

  // The renderer says which card it draws on: the decoder decodes there, and its frames stay there.
  card_frames::announce(&device);
  assert!(
    crate::images::card_frames_adapter().is_some(),
    "a device with NV12 on Direct3D 12 says so"
  );
  let late = opened();
  let on_card = first_frame(&late, true);
  assert_eq!((on_card.width(), on_card.height()), (width, height));
  let pixels = drawn_from(&device, &queue, &on_card);
  // Every sample of gray, and the two of color of every two by two, are memory's.
  assert_eq!(
    differing(&pixels, &memory, wide, high),
    (0, 0, 0),
    "the pixels that differ in gray and in color of {}, and the most one is off by",
    wide * high
  );
  // The picture is a picture: the clip's first frame is not one flat color.
  let first = pixels[0];
  assert!(
    pixels.chunks(4).any(|pixel| pixel[0].abs_diff(first) > 32),
    "the frame has light and dark in it"
  );

  // The media that opened before anything drew on a card (a player on an app's first screen) starts over on
  // the card by itself, where it was, and its frame there is the same one.
  let moved = first_frame(&early, true);
  assert_eq!(
    differing(&drawn_from(&device, &queue, &moved), &memory, wide, high),
    (0, 0, 0),
    "the frame of the media that started over on the card"
  );
  let state = early.state();
  assert_eq!((state.error, state.playing, state.position), (None, false, 0.0));

  // Played, its frames go on coming on the card, each in another of its textures, and it is another picture.
  let frames = moved
    .native()
    .and_then(|native| native.payload::<CardFrames>())
    .expect("the frames of the card")
    .clone();
  let shown = || frames.shown().expect("a frame is shown").surface();
  let (before, slot) = (moved.version(), shown());
  early.play();
  let started = Instant::now();
  let mut slots = std::collections::BTreeSet::from([slot]);
  while started.elapsed() < Duration::from_millis(600) {
    slots.insert(shown());
    std::thread::sleep(Duration::from_millis(5));
  }
  early.pause();
  let shown = moved.version() - before;
  assert!(
    (10..=22).contains(&shown),
    "about 18 frames of 30 a second in 0.6 s: {shown}"
  );
  assert_eq!(
    slots.len(),
    frames.surfaces().len(),
    "every texture took its turn: {slots:?}"
  );
  let later = drawn_from(&device, &queue, &moved);
  let (gray, ..) = differing(&later, &memory, wide, high);
  assert!(
    gray > wide * high / 100,
    "a frame half a second on is another picture: {gray} pixels differ"
  );
  assert_eq!(early.state().error, None);
  crate::images::set_card_frames_adapter(None);
}

/// What stands for a decoder that is not lurq's: a Direct3D 11 device on the card `device` draws on, with a
/// fence it signals as it writes.
struct Decoder {
  device: ID3D11Device,
  context: ID3D11DeviceContext,
  fence: ID3D11Fence,
  signalled: u64,
}

impl Decoder {
  fn on_the_card_of(device: &wgpu::Device) -> Self {
    // SAFETY: the card of wgpu's device is read.
    let luid: LUID = unsafe {
      device
        .as_hal::<wgpu::hal::api::Dx12>()
        .expect("a device of Direct3D 12")
        .raw_device()
        .GetAdapterLuid()
    };
    Self::on_the_card(luid)
  }

  /// A decoder on the card named `luid`.
  fn on_the_card(luid: LUID) -> Self {
    // SAFETY: a device of this test's own is made on the card.
    unsafe {
      let cards: IDXGIFactory4 = CreateDXGIFactory1().unwrap();
      let card: IDXGIAdapter = cards.EnumAdapterByLuid(luid).unwrap();
      let (mut made, mut context): (Option<ID3D11Device>, Option<ID3D11DeviceContext>) = (None, None);
      D3D11CreateDevice(
        &card,
        D3D_DRIVER_TYPE_UNKNOWN,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
        D3D11_SDK_VERSION,
        Some(&mut made),
        None,
        Some(&mut context),
      )
      .unwrap();
      let (made, context) = (made.unwrap(), context.unwrap());
      let mut fence: Option<ID3D11Fence> = None;
      made
        .cast::<ID3D11Device5>()
        .unwrap()
        .CreateFence(0, D3D11_FENCE_FLAG_SHARED, &mut fence)
        .unwrap();
      Self {
        device: made,
        context,
        fence: fence.unwrap(),
        signalled: 0,
      }
    }
  }

  /// A handle of the fence, for the frames to keep and close.
  fn fence(&self) -> isize {
    const GENERIC_ALL: u32 = 0x1000_0000;
    // SAFETY: the fence was made to be shared.
    unsafe {
      self
        .fence
        .CreateSharedHandle(None, GENERIC_ALL, PCWSTR::null())
        .unwrap()
        .0 as isize
    }
  }

  /// A shared texture of `format`, and a handle of it for the frames to keep and close.
  fn texture(&self, format: DXGI_FORMAT, width: u32, height: u32) -> (ID3D11Texture2D, isize) {
    let like = D3D11_TEXTURE2D_DESC {
      Width: width,
      Height: height,
      MipLevels: 1,
      ArraySize: 1,
      Format: format,
      SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
      Usage: D3D11_USAGE_DEFAULT,
      BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
      CPUAccessFlags: 0,
      MiscFlags: (D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0 | D3D11_RESOURCE_MISC_SHARED.0) as u32,
    };
    // SAFETY: a texture of this test's own is made, and a handle of it.
    unsafe {
      let mut texture = None;
      self.device.CreateTexture2D(&like, None, Some(&mut texture)).unwrap();
      let texture = texture.unwrap();
      let handle = texture
        .cast::<IDXGIResource1>()
        .unwrap()
        .CreateSharedHandle(None, DXGI_SHARED_RESOURCE_READ.0, PCWSTR::null())
        .unwrap();
      (texture, handle.0 as isize)
    }
  }

  /// Writes `bytes`, in rows of `pitch`, into the texture.
  fn write(&self, texture: &ID3D11Texture2D, bytes: &[u8], pitch: u32) {
    // SAFETY: the bytes are as many as the texture's rows of this pitch.
    unsafe {
      self
        .context
        .UpdateSubresource(texture, 0, None, bytes.as_ptr().cast(), pitch, 0);
    }
  }

  /// Waits until the card has done what was written so far: what a decoder with no fence does before it shows
  /// a frame.
  fn settle(&self) {
    // SAFETY: a query of this device's own is made and asked.
    unsafe {
      let mut done = None;
      self
        .device
        .CreateQuery(
          &D3D11_QUERY_DESC {
            Query: D3D11_QUERY_EVENT,
            MiscFlags: 0,
          },
          Some(&mut done),
        )
        .unwrap();
      let done = done.unwrap();
      self.context.End(&done);
      self.context.Flush();
      let started = Instant::now();
      loop {
        let mut finished = windows::core::BOOL(0);
        let asked = self.context.GetData(
          &done,
          Some((&raw mut finished).cast()),
          std::mem::size_of::<windows::core::BOOL>() as u32,
          0,
        );
        if asked.is_err() || finished.as_bool() || started.elapsed() > Duration::from_secs(2) {
          return;
        }
        std::thread::yield_now();
      }
    }
  }

  /// Signals the fence after what was written so far, and answers with the value it will have then.
  fn signal(&mut self) -> u64 {
    self.signalled += 1;
    // SAFETY: the fence is this device's.
    unsafe {
      self
        .context
        .cast::<ID3D11DeviceContext4>()
        .unwrap()
        .Signal(&self.fence, self.signalled)
        .unwrap();
      self.context.Flush();
    }
    self.signalled
  }
}

/// What a decoder puts in a frame's lease: it says when it was let go of.
struct Returned(Arc<AtomicBool>);

impl Drop for Returned {
  fn drop(&mut self) {
    self.0.store(true, Ordering::SeqCst);
  }
}

fn lease() -> (Returned, Arc<AtomicBool>) {
  let returned = Arc::new(AtomicBool::new(false));
  (Returned(returned.clone()), returned)
}

/// Polls the device until `is` holds, for at most five seconds; whether it came to hold.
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

/// The bytes of a texture of one plane, `bytes` to a pixel, read back.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, bytes: u32) -> Vec<u8> {
  let (width, height) = (texture.width(), texture.height());
  let row = (width * bytes).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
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
  let mut pixels = Vec::with_capacity((width * height * bytes) as usize);
  for line in mapped.chunks(row as usize) {
    pixels.extend_from_slice(&line[..(width * bytes) as usize]);
  }
  pixels
}

/// The frames opened as the renderer opens them, bound to nothing: the test draws them itself.
fn opened_frames(
  device: &wgpu::Device,
  frames: &CardFrames,
  picture: (u32, u32),
  leases: &card_frames::Leases,
) -> card_frames::Opened {
  let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
    label: None,
    entries: &[],
  });
  let mut readers = card_copies::Readers::default();
  let opened = card_frames::Opened::open(device, frames, picture, leases, &mut readers, |_, _| {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: None,
      layout: &layout,
      entries: &[],
    })
  });
  assert_eq!(
    frames.way(),
    Some(CardFramesWay::Card),
    "the renderer's device opens the decoder's surfaces"
  );
  opened
}

const WIDE: u32 = 256;
/// The texture is as high as what is coded, and the picture two rows less: 1088 and 1080, in small.
const HIGH: u32 = 8;
const PICTURE: u32 = 6;

#[test]
fn a_decoder_of_the_apps_own_shows_frames_when_they_are_written_and_gets_its_textures_back() {
  let Some((device, queue)) = device() else {
    eprintln!("skipped: this card has no Direct3D 12 device with NV12 textures");
    return;
  };
  let mut decoder = Decoder::on_the_card_of(&device);
  let leases = card_frames::Leases::default();

  // Two surfaces of gray and color apart, as a decoder gives them that cannot write one NV12 texture.
  let surfaces: Vec<_> = (0..2)
    .map(|_| {
      let (gray, gray_handle) = decoder.texture(DXGI_FORMAT_R8_UNORM, WIDE, HIGH);
      let (color, color_handle) = decoder.texture(DXGI_FORMAT_R8G8_UNORM, WIDE / 2, HIGH / 2);
      (
        gray,
        color,
        CardSurface::Planes {
          gray: gray_handle,
          color: color_handle,
        },
      )
    })
    .collect();
  // SAFETY: the handles are of textures and of a fence made to be shared, of one kind and size, given away.
  let frames = unsafe { CardFrames::with_fence(surfaces.iter().map(|surface| surface.2).collect(), decoder.fence()) };
  let image = NativeImageData::from_card_frames(WIDE, PICTURE, frames.clone()).image_data();
  assert_eq!(image.format(), ImagePixelFormat::Nv12);
  let mut opened = opened_frames(&device, &frames, (WIDE, PICTURE), &leases);
  let write = |decoder: &mut Decoder, surface: usize, gray: u8, color: u8| {
    decoder.write(&surfaces[surface].0, &vec![gray; (WIDE * HIGH) as usize], WIDE);
    decoder.write(&surfaces[surface].1, &vec![color; (WIDE * HIGH / 2) as usize], WIDE);
    decoder.signal()
  };
  let grays = |opened: &card_frames::Opened| {
    let (_, slot) = opened.drawn().expect("a frame is drawn");
    let (gray, color) = (
      read(&device, &queue, &slot.textures()[0], 1),
      read(&device, &queue, &slot.textures()[1], 2),
    );
    (
      (*gray.iter().min().unwrap(), *gray.iter().max().unwrap()),
      (*color.iter().min().unwrap(), *color.iter().max().unwrap()),
    )
  };

  // Nothing was shown: nothing is drawn.
  opened.pick(&queue);
  assert!(opened.drawn().is_none());

  // The first frame: written, and shown with the value its fence has once it is.
  let (first, first_returned) = lease();
  let ready = write(&mut decoder, 0, 10, 20);
  frames.show(CardFrame::of(0).ready_at(ready).lease(first));
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      opened.drawn().is_some()
    }),
    "the first frame is never drawn"
  );
  assert_eq!(opened.drawn().map(|(surface, _)| surface), Some(0));
  assert_eq!(grays(&opened), ((10, 10), (20, 20)));

  // The second is shown before it is written: the first stays, and nothing waits.
  let (second, second_returned) = lease();
  frames.show(CardFrame::of(1).ready_at(ready + 1).lease(second));
  for _ in 0..20 {
    opened.pick(&queue);
    std::thread::sleep(Duration::from_millis(5));
  }
  assert_eq!(
    opened.drawn().map(|(surface, _)| surface),
    Some(0),
    "a frame that is not written yet is not drawn"
  );
  assert!(!first_returned.load(Ordering::SeqCst));
  // Written, it is the one drawn.
  assert_eq!(write(&mut decoder, 1, 200, 90), ready + 1);
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      opened.drawn().is_some_and(|(surface, _)| surface == 1)
    }),
    "the second frame is never drawn"
  );
  assert_eq!(grays(&opened), ((200, 200), (90, 90)));
  // The first is kept until the card has done what drew it, and then given back; the second is drawn still.
  assert!(
    !first_returned.load(Ordering::SeqCst),
    "the card may still be drawing the first"
  );
  leases.let_go_after(&queue);
  assert!(
    comes(&device, || first_returned.load(Ordering::SeqCst)),
    "the first is never given back"
  );
  assert!(!second_returned.load(Ordering::SeqCst));

  // A frame another takes the place of before anything drew it is given back at once.
  let ((third, third_returned), (fourth, fourth_returned)) = (lease(), lease());
  frames.show(CardFrame::of(0).ready_at(ready + 2).lease(third));
  frames.show(CardFrame::of(0).ready_at(ready + 3).lease(fourth));
  assert!(third_returned.load(Ordering::SeqCst));
  assert!(!fourth_returned.load(Ordering::SeqCst));

  // The picture is the top six rows of eight: it is drawn from a row within its lower edge, for the color.
  assert_eq!(opened.part([0.0, 0.0], [1.0, 1.0]), ([0.0, 0.0], [1.0, 5.0 / 8.0]));
  // A part the frame says itself, and half of the picture's width within it.
  let (cropped, _) = lease();
  let crop = CardCrop {
    left: 16,
    top: 2,
    width: 128,
    height: 4,
  };
  decoder.signal();
  decoder.signal();
  frames.show(CardFrame::of(0).crop(crop).lease(cropped));
  opened.pick(&queue);
  assert_eq!(opened.drawn().map(|(surface, _)| surface), Some(0));
  let (from, to) = opened.part([0.5, 0.0], [1.0, 1.0]);
  let (left, right) = (17.0 / 256.0, 143.0 / 256.0);
  assert!((from[0] - (left + right) / 2.0).abs() < 1e-6 && (to[0] - right).abs() < 1e-6);
  assert_eq!((from[1], to[1]), (3.0 / 8.0, 5.0 / 8.0));

  // No longer on the screen, what was drawn last is given back once the card has finished, and not before.
  assert!(fourth_returned.load(Ordering::SeqCst), "the fourth was never drawn");
  drop(opened);
  assert!(!second_returned.load(Ordering::SeqCst));
  leases.let_go_after(&queue);
  assert!(
    comes(&device, || second_returned.load(Ordering::SeqCst)),
    "the second is never given back"
  );

  // One NV12 texture: its two planes are drawn as the frames of lurq's own media are.
  let (nv12, handle) = decoder.texture(DXGI_FORMAT_NV12, WIDE, HIGH);
  let mut bytes = vec![77_u8; (WIDE * HIGH) as usize];
  bytes.extend((0..WIDE * HIGH / 4).flat_map(|_| [90_u8, 160]));
  decoder.write(&nv12, &bytes, WIDE);
  decoder.signal();
  // SAFETY: the handle is of an NV12 texture made to be shared, given away.
  let frames = unsafe { CardFrames::new(vec![CardSurface::Nv12(handle)]) };
  frames.show(CardFrame::of(0));
  let mut opened = opened_frames(&device, &frames, (WIDE, HIGH), &leases);
  opened.pick(&queue);
  let (_, slot) = opened.drawn().expect("the NV12 frame is drawn");
  let pixels = drawn(&device, &queue, &slot.textures()[0], WIDE, HIGH);
  assert!(
    pixels.chunks(4).all(|pixel| pixel[..3] == [77, 90, 160]),
    "the gray and the color of the NV12 frame: {:?}",
    &pixels[..4]
  );
  assert_eq!(opened.part([0.0, 0.0], [1.0, 1.0]), ([0.0, 0.0], [1.0, 1.0]));

  // One texture of red, green and blue, as a decoder gives that converts on the card.
  let (rgba, handle) = decoder.texture(DXGI_FORMAT_R8G8B8A8_UNORM, WIDE, HIGH);
  let bytes: Vec<u8> = (0..WIDE * HIGH).flat_map(|_| [10_u8, 20, 30, 255]).collect();
  decoder.write(&rgba, &bytes, WIDE * 4);
  decoder.signal();
  // SAFETY: the handle is of a texture of red, green, blue and alpha made to be shared, given away.
  let frames = unsafe { CardFrames::new(vec![CardSurface::Rgba(handle)]) };
  let image = NativeImageData::from_card_frames(WIDE, HIGH, frames.clone()).image_data();
  assert_eq!(image.format(), ImagePixelFormat::Rgba8);
  frames.show(CardFrame::of(0));
  let mut opened = opened_frames(&device, &frames, (WIDE, HIGH), &leases);
  opened.pick(&queue);
  assert!(opened.is_rgba());
  let (_, slot) = opened.drawn().expect("the frame of red, green and blue is drawn");
  assert!(slot.second.is_none());
  let pixels = read(&device, &queue, &slot.textures()[0], 4);
  assert!(
    pixels.chunks(4).all(|pixel| pixel == [10, 20, 30, 255]),
    "the red, green and blue of the frame: {:?}",
    &pixels[..4]
  );
}

/// A device on the system's card of software, which every Windows has beside its real ones; `None` where wgpu
/// makes none on it.
fn software_device() -> Option<(wgpu::Device, wgpu::Queue)> {
  let instance = wgpu::Instance::new(super::instance_descriptor(
    wgpu::Backends::DX12,
    wgpu::InstanceFlags::from_build_config(),
  ));
  let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
    force_fallback_adapter: true,
    ..Default::default()
  }))
  .ok()?;
  pollster::block_on(adapter.request_device(&super::device_descriptor(
    &adapter,
    wgpu::Features::empty(),
    &wgpu::Limits::default(),
  )))
  .ok()
}

/// The card `device` is on.
fn card_of(device: &wgpu::Device) -> (u32, i32) {
  // SAFETY: the card of wgpu's device is read.
  let card = unsafe {
    device
      .as_hal::<wgpu::hal::api::Dx12>()
      .expect("a device of Direct3D 12")
      .raw_device()
      .GetAdapterLuid()
  };
  (card.LowPart, card.HighPart)
}

/// The frames opened to be copied through memory though `device` could open them itself, bound to nothing.
fn copied_frames(
  device: &wgpu::Device,
  frames: &CardFrames,
  picture: (u32, u32),
  leases: &card_frames::Leases,
  readers: &mut card_copies::Readers,
) -> card_frames::Opened {
  let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
    label: None,
    entries: &[],
  });
  card_frames::Opened::through_memory(device, frames, picture, leases, readers, |_, _| {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: None,
      layout: &layout,
      entries: &[],
    })
  })
}

/// The least and the greatest byte of the gray that is drawn, and of the color.
fn drawn_grays(
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  opened: &card_frames::Opened,
) -> Option<((u8, u8), (u8, u8))> {
  let (_, slot) = opened.drawn()?;
  let (gray, color) = (
    read(device, queue, &slot.textures()[0], 1),
    read(device, queue, &slot.textures()[1], 2),
  );
  Some((
    (*gray.iter().min().unwrap(), *gray.iter().max().unwrap()),
    (*color.iter().min().unwrap(), *color.iter().max().unwrap()),
  ))
}

#[test]
fn the_frames_of_a_decoder_on_another_card_come_through_memory() {
  let Some((device, queue)) = device() else {
    eprintln!("skipped: this card has no Direct3D 12 device with NV12 textures");
    return;
  };
  let mut decoder = Decoder::on_the_card_of(&device);
  let leases = card_frames::Leases::default();
  let mut readers = card_copies::Readers::default();

  // Two surfaces of gray and color apart, with a fence, copied through memory.
  let surfaces: Vec<_> = (0..2)
    .map(|_| {
      let (gray, gray_handle) = decoder.texture(DXGI_FORMAT_R8_UNORM, WIDE, HIGH);
      let (color, color_handle) = decoder.texture(DXGI_FORMAT_R8G8_UNORM, WIDE / 2, HIGH / 2);
      (
        gray,
        color,
        CardSurface::Planes {
          gray: gray_handle,
          color: color_handle,
        },
      )
    })
    .collect();
  // SAFETY: the handles are of textures and of a fence made to be shared, of one kind and size, given away.
  let frames = unsafe { CardFrames::with_fence(surfaces.iter().map(|surface| surface.2).collect(), decoder.fence()) };
  assert_eq!(frames.way(), None, "nothing has opened the frames yet");
  let mut opened = copied_frames(&device, &frames, (WIDE, PICTURE), &leases, &mut readers);
  assert_eq!(frames.way(), Some(CardFramesWay::Memory));
  let write = |decoder: &mut Decoder, surface: usize, gray: u8, color: u8| {
    decoder.write(&surfaces[surface].0, &vec![gray; (WIDE * HIGH) as usize], WIDE);
    decoder.write(&surfaces[surface].1, &vec![color; (WIDE * HIGH / 2) as usize], WIDE);
    decoder.signal()
  };

  // Nothing was shown: nothing is drawn.
  opened.pick(&queue);
  assert!(opened.drawn().is_none());

  // The first frame is read from its card and is what the renderer's textures hold.
  let (first, first_returned) = lease();
  let ready = write(&mut decoder, 0, 10, 20);
  frames.show(CardFrame::of(0).ready_at(ready).lease(first));
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      opened.drawn().is_some()
    }),
    "the first frame never comes"
  );
  assert_eq!(drawn_grays(&device, &queue, &opened), Some(((10, 10), (20, 20))));
  assert!(!first_returned.load(Ordering::SeqCst), "it is the frame to show still");

  // The second is shown before it is written. The first is on the screen from the renderer's own textures, and
  // nothing draws the decoder's: it has its texture back at once, with no card to wait for.
  let (second, second_returned) = lease();
  frames.show(CardFrame::of(1).ready_at(ready + 1).lease(second));
  assert!(
    first_returned.load(Ordering::SeqCst),
    "the first is read: its texture is the decoder's again"
  );
  for _ in 0..20 {
    opened.pick(&queue);
    std::thread::sleep(Duration::from_millis(5));
  }
  assert_eq!(
    drawn_grays(&device, &queue, &opened),
    Some(((10, 10), (20, 20))),
    "a frame that is not written yet is not copied"
  );
  // Written, it comes.
  assert_eq!(write(&mut decoder, 1, 200, 90), ready + 1);
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      drawn_grays(&device, &queue, &opened) == Some(((200, 200), (90, 90)))
    }),
    "the second frame never comes"
  );
  assert!(!second_returned.load(Ordering::SeqCst));
  // The picture is a part of its texture as it is on the card.
  assert_eq!(opened.part([0.0, 0.0], [1.0, 1.0]), ([0.0, 0.0], [1.0, 5.0 / 8.0]));
  // A frame another takes the place of is let go of: at once where its copy was not begun, and once it is read
  // where it was.
  let (third, third_returned) = lease();
  let ready = write(&mut decoder, 0, 30, 40);
  frames.show(CardFrame::of(0).ready_at(ready).lease(third));
  assert!(second_returned.load(Ordering::SeqCst));
  opened.pick(&queue);
  frames.show(CardFrame::of(1).ready_at(ready));
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      third_returned.load(Ordering::SeqCst)
    }),
    "the third is never given back"
  );
  drop(opened);

  // One NV12 texture: its gray and its color are read from the one texture.
  let (nv12, handle) = decoder.texture(DXGI_FORMAT_NV12, WIDE, HIGH);
  let mut bytes = vec![77_u8; (WIDE * HIGH) as usize];
  bytes.extend((0..WIDE * HIGH / 4).flat_map(|_| [90_u8, 160]));
  decoder.write(&nv12, &bytes, WIDE);
  decoder.signal();
  // SAFETY: the handle is of an NV12 texture made to be shared, given away.
  let frames = unsafe { CardFrames::new(vec![CardSurface::Nv12(handle)]) };
  frames.show(CardFrame::of(0));
  let mut opened = copied_frames(&device, &frames, (WIDE, HIGH), &leases, &mut readers);
  assert_eq!(frames.way(), Some(CardFramesWay::Memory));
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      opened.drawn().is_some()
    }),
    "the NV12 frame never comes"
  );
  assert_eq!(drawn_grays(&device, &queue, &opened), Some(((77, 77), (90, 160))));
  let (_, slot) = opened.drawn().unwrap();
  let color = read(&device, &queue, &slot.textures()[1], 2);
  assert!(
    color.chunks(2).all(|pair| pair == [90, 160]),
    "the color: {:?}",
    &color[..4]
  );
  drop(opened);

  // One texture of red, green and blue.
  let (rgba, handle) = decoder.texture(DXGI_FORMAT_R8G8B8A8_UNORM, WIDE, HIGH);
  let bytes: Vec<u8> = (0..WIDE * HIGH).flat_map(|_| [10_u8, 20, 30, 255]).collect();
  decoder.write(&rgba, &bytes, WIDE * 4);
  decoder.signal();
  // SAFETY: the handle is of a texture of red, green, blue and alpha made to be shared, given away.
  let frames = unsafe { CardFrames::new(vec![CardSurface::Rgba(handle)]) };
  frames.show(CardFrame::of(0));
  let mut opened = copied_frames(&device, &frames, (WIDE, HIGH), &leases, &mut readers);
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      opened.drawn().is_some()
    }),
    "the frame of red, green and blue never comes"
  );
  let (_, slot) = opened.drawn().unwrap();
  assert!(slot.second.is_none());
  let pixels = read(&device, &queue, &slot.textures()[0], 4);
  assert!(
    pixels.chunks(4).all(|pixel| pixel == [10, 20, 30, 255]),
    "the red, green and blue of the frame: {:?}",
    &pixels[..4]
  );
  drop(opened);

  // A handle that is no texture is opened by no card: nothing is drawn, and the frames say so.
  // SAFETY: the handle is one made to be shared and given away; that it is a fence's is what is tried.
  let frames = unsafe { CardFrames::new(vec![CardSurface::Nv12(decoder.fence())]) };
  frames.show(CardFrame::of(0));
  let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
    label: None,
    entries: &[],
  });
  let nothing = |device: &wgpu::Device| {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: None,
      layout: &layout,
      entries: &[],
    })
  };
  let mut opened = card_frames::Opened::open(&device, &frames, (WIDE, HIGH), &leases, &mut readers, |_, _| {
    nothing(&device)
  });
  assert_eq!(frames.way(), Some(CardFramesWay::Nowhere));
  opened.pick(&queue);
  assert!(opened.drawn().is_none());
  drop(opened);

  // Really another card: the system's card of software draws, and the decoder is on the real one. The device
  // that draws opens nothing of the decoder's; the real card's does, and the frame comes through memory.
  let Some((soft, soft_queue)) = software_device() else {
    eprintln!("not run: no device on the system's card of software");
    return;
  };
  if card_of(&soft) == card_of(&device) {
    eprintln!("not run: the only card here is the card of software");
    return;
  }
  let (gray, gray_handle) = decoder.texture(DXGI_FORMAT_R8_UNORM, WIDE, HIGH);
  let (color, color_handle) = decoder.texture(DXGI_FORMAT_R8G8_UNORM, WIDE / 2, HIGH / 2);
  // SAFETY: the handles are of textures and of a fence made to be shared, given away.
  let frames = unsafe {
    CardFrames::with_fence(
      vec![CardSurface::Planes {
        gray: gray_handle,
        color: color_handle,
      }],
      decoder.fence(),
    )
  };
  let soft_layout = soft.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
    label: None,
    entries: &[],
  });
  let mut readers = card_copies::Readers::default();
  let mut opened = card_frames::Opened::open(&soft, &frames, (WIDE, PICTURE), &leases, &mut readers, |_, _| {
    soft.create_bind_group(&wgpu::BindGroupDescriptor {
      label: None,
      layout: &soft_layout,
      entries: &[],
    })
  });
  assert_eq!(
    frames.way(),
    Some(CardFramesWay::Memory),
    "the card that draws opens nothing of another card's, and the other card does"
  );
  decoder.write(&gray, &vec![123; (WIDE * HIGH) as usize], WIDE);
  decoder.write(&color, &vec![45; (WIDE * HIGH / 2) as usize], WIDE);
  let ready = decoder.signal();
  let (other, other_returned) = lease();
  frames.show(CardFrame::of(0).ready_at(ready).lease(other));
  assert!(
    comes(&soft, || {
      opened.pick(&soft_queue);
      opened.drawn().is_some()
    }),
    "the frame of the other card never comes"
  );
  assert_eq!(drawn_grays(&soft, &soft_queue, &opened), Some(((123, 123), (45, 45))));
  frames.show(CardFrame::of(0).ready_at(ready + 1));
  assert!(other_returned.load(Ordering::SeqCst));
}

/// Waits until `is` holds, for at most ten seconds; whether it came to hold.
fn becomes(mut is: impl FnMut() -> bool) -> bool {
  let started = Instant::now();
  while started.elapsed() < Duration::from_secs(10) {
    if is() {
      return true;
    }
    std::thread::sleep(Duration::from_millis(10));
  }
  false
}

#[test]
fn a_media_whose_card_is_reset_is_opened_again_where_it_was() {
  let Some((device, queue)) = device() else {
    eprintln!("skipped: this card has no Direct3D 12 device with NV12 textures");
    return;
  };
  let _alone = ON_THE_CARD.lock();
  card_frames::announce(&device);
  let media = opened();
  let first = first_frame(&media, true);
  let frames_of = |image: &ImageData| {
    image
      .native()
      .and_then(|native| native.payload::<CardFrames>())
      .expect("the frames of the card")
      .clone()
  };
  let before = frames_of(&first);
  // Sent on, paused: the frame there is shown.
  media.seek(5.0);
  assert!(
    becomes(|| before.count() >= 2),
    "the frame it was sent to is never shown"
  );
  let there = drawn_from(&device, &queue, &first);

  // The card is reset: the device the media decodes on is removed, which the next frame it shows finds.
  crate::media::lose_card_for_test();
  media.seek(5.0);
  // It is opened again on another device, with other textures, and shows the frame where it was.
  assert!(
    becomes(|| {
      media.frame().is_some_and(|image| {
        image.native().map(|native| native.backend()) == Some(NativeImageBackend::CardFrames)
          && !frames_of(&image).same(&before)
          && frames_of(&image).shown().is_some()
      })
    }),
    "the media is not opened again: {:?}",
    media.state()
  );
  assert_eq!(media.state().error, None);
  let state = media.state();
  assert!(
    (state.position - 5.0).abs() < 0.2 && !state.playing,
    "it is where it was, paused as it was: {state:?}"
  );
  let again = drawn_from(
    &device,
    &queue,
    &media.frame().expect("the image of the media opened again"),
  );
  let differ = again.iter().zip(&there).filter(|(now, was)| now != was).count();
  assert_eq!(
    (again.len(), differ),
    (there.len(), 0),
    "the frame shown after the reset is the frame that was shown before it"
  );
  // And it plays on.
  let shown = frames_of(&media.frame().unwrap());
  let count = shown.count();
  media.play();
  assert!(
    becomes(|| shown.count() > count + 5),
    "it does not play after the reset"
  );
  media.pause();
  assert_eq!(media.state().error, None);
  crate::images::set_card_frames_adapter(None);
}

/// A device of Vulkan that takes textures Direct3D shares, with its adapter; `None` where the card has none.
fn vulkan_device() -> Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
  // The program's one instance among Vulkan: a second one beside it ends the program.
  let instance = super::new_instance(wgpu::Backends::VULKAN);
  let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
  let (device, queue) = pollster::block_on(adapter.request_device(&super::device_descriptor(
    &adapter,
    wgpu::Features::empty(),
    &wgpu::Limits::default(),
  )))
  .ok()?;
  super::card_frames::vulkan_takes_win32_handles(&device).then_some((adapter, device, queue))
}

#[test]
fn under_vulkan_the_frames_of_a_decoder_stay_on_the_card_but_for_one_nv12_texture() {
  // Held before the device is asked for: the program's one instance among Vulkan, asked for its cards while
  // another test's device of it works, ended the program in NVIDIA's driver now and then.
  let _alone = ON_THE_CARD.lock();
  let Some((adapter, device, queue)) = vulkan_device() else {
    eprintln!("skipped: no card with Vulkan that takes the textures Direct3D shares");
    return;
  };
  // The renderer says which card it draws on, found among the system's cards: the decoder decodes there.
  crate::images::set_card_frames_adapter(None);
  assert!(
    !card_frames::announce(&device),
    "a device of Vulkan is not one of Direct3D 12"
  );
  assert!(card_frames::announce_vulkan(&device, &adapter));
  let (low, high) = crate::images::card_frames_adapter().expect("the card a device of Vulkan draws on");
  let mut decoder = Decoder::on_the_card(LUID {
    LowPart: low,
    HighPart: high,
  });
  let leases = card_frames::Leases::default();
  let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
    label: None,
    entries: &[],
  });
  let open = |frames: &CardFrames, picture: (u32, u32)| {
    let mut readers = card_copies::Readers::default();
    card_frames::Opened::open(&device, frames, picture, &leases, &mut readers, |_, _| {
      device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[],
      })
    })
  };

  // Gray and color apart, with a fence: taken by Vulkan, and drawn where the decoder put them.
  let (gray, gray_handle) = decoder.texture(DXGI_FORMAT_R8_UNORM, WIDE, HIGH);
  let (color, color_handle) = decoder.texture(DXGI_FORMAT_R8G8_UNORM, WIDE / 2, HIGH / 2);
  // SAFETY: the handles are of textures and of a fence made to be shared, given away.
  let frames = unsafe {
    CardFrames::with_fence(
      vec![CardSurface::Planes {
        gray: gray_handle,
        color: color_handle,
      }],
      decoder.fence(),
    )
  };
  let mut opened = open(&frames, (WIDE, PICTURE));
  assert_eq!(
    frames.way(),
    Some(CardFramesWay::Card),
    "Vulkan takes gray and color apart"
  );
  opened.pick(&queue);
  assert!(opened.drawn().is_none());
  // Shown before it is written: not drawn until the fence, which Direct3D 11 is asked of, says so.
  let (first, first_returned) = lease();
  let ready = decoder.signalled + 1;
  frames.show(CardFrame::of(0).ready_at(ready).lease(first));
  for _ in 0..10 {
    opened.pick(&queue);
    std::thread::sleep(Duration::from_millis(5));
  }
  assert!(opened.drawn().is_none(), "a frame that is not written yet is not drawn");
  decoder.write(&gray, &vec![33; (WIDE * HIGH) as usize], WIDE);
  decoder.write(&color, &vec![44; (WIDE * HIGH / 2) as usize], WIDE);
  assert_eq!(decoder.signal(), ready);
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      opened.drawn().is_some()
    }),
    "the frame is never drawn"
  );
  // What Vulkan reads of the textures is what Direct3D wrote in them: nothing was copied.
  assert_eq!(drawn_grays(&device, &queue, &opened), Some(((33, 33), (44, 44))));
  // Written again, the same textures hold the next frame.
  decoder.write(&gray, &vec![150; (WIDE * HIGH) as usize], WIDE);
  decoder.write(&color, &vec![60; (WIDE * HIGH / 2) as usize], WIDE);
  let ready = decoder.signal();
  frames.show(CardFrame::of(0).ready_at(ready));
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      drawn_grays(&device, &queue, &opened) == Some(((150, 150), (60, 60)))
    }),
    "the next frame is never seen in the same textures"
  );
  // The textures hold the next frame as soon as it is written; it is the one drawn once its fence says so,
  // and the first is given back when the card has done what drew it.
  assert!(
    comes(&device, || {
      opened.pick(&queue);
      leases.let_go_after(&queue);
      first_returned.load(Ordering::SeqCst)
    }),
    "the first is never given back"
  );
  drop(opened);

  // One texture of red, green and blue: taken too.
  let (rgba, handle) = decoder.texture(DXGI_FORMAT_R8G8B8A8_UNORM, WIDE, HIGH);
  let bytes: Vec<u8> = (0..WIDE * HIGH).flat_map(|_| [10_u8, 20, 30, 255]).collect();
  decoder.write(&rgba, &bytes, WIDE * 4);
  // SAFETY: the handle is of a texture of red, green, blue and alpha made to be shared, given away.
  let frames = unsafe { CardFrames::new(vec![CardSurface::Rgba(handle)]) };
  // There is no fence here: the writing is waited for, as a decoder without one waits before it shows a frame.
  decoder.settle();
  frames.show(CardFrame::of(0));
  let mut opened = open(&frames, (WIDE, HIGH));
  assert_eq!(
    frames.way(),
    Some(CardFramesWay::Card),
    "Vulkan takes red, green and blue"
  );
  opened.pick(&queue);
  let (_, slot) = opened.drawn().expect("the frame of red, green and blue is drawn");
  let pixels = read(&device, &queue, &slot.textures()[0], 4);
  assert!(
    pixels.chunks(4).all(|pixel| pixel == [10, 20, 30, 255]),
    "the red, green and blue of the frame: {:?}",
    &pixels[..4]
  );
  drop(opened);

  // One NV12 texture is given to Vulkan on a card of AMD's, and stays there; another card is not given it (an
  // RTX loses its device for it), and its frame comes through memory.
  let given = crate::images::card_frames_nv12();
  assert_eq!(given, adapter.get_info().vendor == 0x1002);
  let (nv12, handle) = decoder.texture(DXGI_FORMAT_NV12, WIDE, HIGH);
  let mut bytes = vec![77_u8; (WIDE * HIGH) as usize];
  bytes.extend((0..WIDE * HIGH / 4).flat_map(|_| [90_u8, 160]));
  decoder.write(&nv12, &bytes, WIDE);
  decoder.signal();
  decoder.settle();
  // SAFETY: the handle is of an NV12 texture made to be shared, given away.
  let frames = unsafe { CardFrames::new(vec![CardSurface::Nv12(handle)]) };
  frames.show(CardFrame::of(0));
  let mut opened = open(&frames, (WIDE, HIGH));
  if given {
    assert_eq!(
      frames.way(),
      Some(CardFramesWay::Card),
      "Vulkan takes one NV12 texture on this card"
    );
    opened.pick(&queue);
    let (_, slot) = opened.drawn().expect("the NV12 frame is drawn");
    // What Vulkan draws of its two planes is the gray and the color Direct3D wrote.
    let pixels = drawn(&device, &queue, &slot.textures()[0], WIDE, HIGH);
    assert!(
      pixels.chunks(4).all(|pixel| pixel[..3] == [77, 90, 160]),
      "the gray and the color of the NV12 frame: {:?}",
      &pixels[..4]
    );
  } else {
    assert_eq!(frames.way(), Some(CardFramesWay::Memory));
    assert!(
      comes(&device, || {
        opened.pick(&queue);
        opened.drawn().is_some()
      }),
      "the NV12 frame never comes through memory"
    );
    assert_eq!(drawn_grays(&device, &queue, &opened), Some(((77, 77), (90, 160))));
  }
  drop(opened);
  // And the device is whole after all of it.
  queue.submit([device.create_command_encoder(&Default::default()).finish()]);
  device
    .poll(wgpu::PollType::wait_indefinitely())
    .expect("the card answers");
  crate::images::set_card_frames_adapter(None);
  crate::images::set_card_frames_nv12(true);
}

/// The red, green and blue lurq's own NV12 pipeline draws of a sample of gray and its two of color: BT.709,
/// gray from 16 to 235.
fn drawn_of(gray: u8, u: u8, v: u8) -> [f32; 3] {
  let c = (f32::from(gray) - 16.0).max(0.0) / 255.0;
  let (u, v) = (f32::from(u) / 255.0 - 0.5, f32::from(v) / 255.0 - 0.5);
  [
    1.164383 * c + 1.792741 * v,
    1.164383 * c - 0.213249 * u - 0.532909 * v,
    1.164383 * c + 2.112402 * u,
  ]
  .map(|part| part.clamp(0.0, 1.0) * 255.0)
}

#[test]
fn under_vulkan_a_media_gives_red_green_and_blue_converted_on_the_card() {
  // Held before the device is asked for: the program's one instance among Vulkan, asked for its cards while
  // another test's device of it works, ended the program in NVIDIA's driver now and then.
  let _alone = ON_THE_CARD.lock();
  let Some((adapter, device, queue)) = vulkan_device() else {
    eprintln!("skipped: no card with Vulkan that takes the textures Direct3D shares");
    return;
  };
  // Nothing draws on a card yet: the frame goes through memory, and is what the picture is told by.
  crate::images::set_card_frames_adapter(None);
  let early = opened();
  let in_memory = first_frame(&early, false);
  let (width, height) = (in_memory.width(), in_memory.height());
  let memory = in_memory.data_arc();
  let (wide, high) = (width as usize, height as usize);

  // A renderer of Vulkan says which card it draws on, and whether it draws one NV12 texture where it is: on a
  // card of AMD's it does, and the media gives its frames as it decodes them; elsewhere it converts them.
  assert!(card_frames::announce_vulkan(&device, &adapter));
  let nv12 = crate::images::card_frames_nv12();
  assert_eq!(nv12, adapter.get_info().vendor == 0x1002);
  let late = opened();
  let on_card = first_frame(&late, true);
  assert_eq!((on_card.width(), on_card.height()), (width, height));
  assert_eq!(
    on_card.format(),
    if nv12 {
      ImagePixelFormat::Nv12
    } else {
      ImagePixelFormat::Rgba8
    },
    "the frames are NV12 where the card draws that, and red, green and blue where it does not"
  );
  let frames = on_card
    .native()
    .and_then(|native| native.payload::<CardFrames>())
    .expect("the frames of the card")
    .clone();
  assert_eq!(frames.is_rgba(), !nv12);

  // The renderer takes the textures as they are: nothing is copied through memory.
  let leases = card_frames::Leases::default();
  let mut readers = card_copies::Readers::default();
  let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
    label: None,
    entries: &[],
  });
  let mut opened = card_frames::Opened::open(&device, &frames, (width, height), &leases, &mut readers, |_, _| {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: None,
      layout: &layout,
      entries: &[],
    })
  });
  assert_eq!(
    frames.way(),
    Some(CardFramesWay::Card),
    "Vulkan draws the media's frames where they are"
  );
  opened.pick(&queue);
  let (_, slot) = opened.drawn().expect("the media's frame is drawn");
  if nv12 {
    // The frame as it was decoded: every sample of gray and of color is memory's.
    let pixels = drawn(&device, &queue, &slot.textures()[0], width, height);
    assert_eq!(
      differing(&pixels, &memory, wide, high),
      (0, 0, 0),
      "the pixels that differ in gray and in color of {}, and the most one is off by",
      wide * high
    );
    eprintln!("one NV12 texture, drawn by Vulkan where it is: the frame memory gives, sample for sample");
    let before = frames.count();
    late.play();
    let started = Instant::now();
    while frames.count() < before + 6 && started.elapsed() < Duration::from_secs(5) {
      std::thread::sleep(Duration::from_millis(10));
    }
    late.pause();
    assert!(frames.count() >= before + 6, "the media does not play");
    assert_eq!(late.state().error, None);
    crate::images::set_card_frames_adapter(None);
    crate::images::set_card_frames_nv12(true);
    return;
  }
  assert_eq!(slot.textures()[0].format(), wgpu::TextureFormat::Bgra8Unorm);
  assert_eq!(
    (slot.textures()[0].width(), slot.textures()[0].height()),
    (width, height),
    "the texture is as large as the picture: the part past the picture was left on the decoder's side"
  );
  let pixels = read(&device, &queue, &slot.textures()[0], 4);

  // The picture is the one memory gives, converted as lurq's own pipeline converts it. Where the color is the
  // same all around a pixel the two are told apart by the conversion alone, and there they agree. At an edge of
  // color the card's video processor smooths between its samples of color in its own way, and the two differ:
  // those are few.
  let color = |x: usize, y: usize| {
    let at = wide * high + (y / 2) * wide + (x / 2) * 2;
    (memory[at], memory[at + 1])
  };
  let (mut flat, mut flat_sum, mut flat_most, mut far) = (0_usize, 0.0_f64, 0.0_f32, 0_usize);
  for y in 0..high {
    for x in 0..wide {
      let (u, v) = color(x, y);
      let told = drawn_of(memory[y * wide + x], u, v);
      let pixel = &pixels[(y * wide + x) * 4..][..4];
      // Blue, green, red, as the texture has them.
      let off = (0..3)
        .map(|part| (f32::from(pixel[2 - part]) - told[part]).abs())
        .fold(0.0_f32, f32::max);
      far += usize::from(off > 24.0);
      assert_eq!(pixel[3], 255, "the frame is opaque");
      let around = [
        (-2_i32, 0_i32),
        (2, 0),
        (0, -2),
        (0, 2),
        (-2, -2),
        (2, 2),
        (-2, 2),
        (2, -2),
      ];
      let same = around.iter().all(|(dx, dy)| {
        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
        nx < 0 || ny < 0 || nx >= wide as i32 || ny >= high as i32 || color(nx as usize, ny as usize) == (u, v)
      });
      if same {
        flat += 1;
        flat_sum += f64::from(off);
        flat_most = flat_most.max(off);
      }
    }
  }
  let all = (wide * high) as f64;
  let (flat_part, flat_mean, far) = (flat as f64 / all, flat_sum / flat.max(1) as f64, far as f64 / all);
  eprintln!(
    "converted on the card: flat color is {:.0}% of the picture, off by {flat_mean:.2} a pixel, {flat_most:.0} at most; {:.2}% of all pixels are off by more than 24",
    flat_part * 100.0,
    far * 100.0
  );
  assert!(flat_part > 0.5, "the clip has flat color to tell the conversion by");
  assert!(
    flat_mean < 3.0,
    "the conversion on the card is not lurq's own: off by {flat_mean:.2} a pixel where the color is flat"
  );
  assert!(
    far < 0.08,
    "{:.2}% of the pixels are far off: more than its edges of color",
    far * 100.0
  );
  // And it is a picture: the clip's first frame is not one flat color.
  let first = &pixels[..3];
  assert!(pixels.chunks(4).any(|pixel| pixel[..3] != *first));

  // It plays on: more frames are shown, each in a texture of its own turn.
  let before = frames.count();
  late.play();
  let started = Instant::now();
  while frames.count() < before + 6 && started.elapsed() < Duration::from_secs(5) {
    std::thread::sleep(Duration::from_millis(10));
  }
  late.pause();
  assert!(frames.count() >= before + 6, "the media does not play");
  assert_eq!(late.state().error, None);
  crate::images::set_card_frames_adapter(None);
  crate::images::set_card_frames_nv12(true);
}

#[test]
fn a_device_lost_soon_after_vulkan_was_given_an_nv12_texture_ends_the_giving() {
  let _alone = ON_THE_CARD.lock();
  // A card of AMD's is one the texture is tried on, and no other is.
  assert!(card_frames::nv12_is_tried_on(0x1002));
  assert!(!card_frames::nv12_is_tried_on(0x10DE) && !card_frames::nv12_is_tried_on(0x8086));
  // A device lost with no NV12 texture given to Vulkan changes nothing.
  card_frames::nv12_was_given(None);
  crate::images::set_card_frames_nv12(true);
  card_frames::a_device_is_lost();
  assert!(!card_frames::nv12_is_lost());
  assert!(crate::images::card_frames_nv12());
  // Nor one lost long after the texture was given: it was drawn all that while.
  card_frames::nv12_was_given(Some(Instant::now() - Duration::from_secs(60)));
  card_frames::a_device_is_lost();
  assert!(!card_frames::nv12_is_lost());
  // Lost a moment after: it is lost for that texture, and none is given again, on any card.
  card_frames::nv12_was_given(Some(Instant::now()));
  card_frames::a_device_is_lost();
  assert!(card_frames::nv12_is_lost());
  assert!(
    !crate::images::card_frames_nv12(),
    "what decodes into one NV12 texture is told to give another kind"
  );
  card_frames::forget_the_lost_nv12();
  crate::images::set_card_frames_nv12(true);
}
