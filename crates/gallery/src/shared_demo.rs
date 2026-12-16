//! What stands for an engine of another version of wgpu, on the GPU Viewport page: a thread with a device of wgpu 30
//! of its own, on the card lurq draws on, that draws turning rings into the textures lurq shares with it
//! (`lurq::images::SharedFrames`) and shows them. lurq draws with wgpu 31: nothing of one is a type of the other,
//! and the engine reaches lurq's textures and fence by the handles Windows shares them by. It is the code of
//! `crates/lurq/examples/shared_frames.rs`, with rings in place of the triangle.

use std::{
  collections::HashMap,
  sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
  },
  time::{Duration, Instant},
};

use lurq::images::{SharedFrame, SharedFrames};
use wgpu30 as engine_wgpu;
use windows::Win32::{
  Foundation::HANDLE,
  Graphics::Direct3D12::{ID3D12Fence, ID3D12Resource},
};

/// The format lurq makes the textures in, holding a screen's bytes.
const FORMAT: engine_wgpu::TextureFormat = engine_wgpu::TextureFormat::Bgra8Unorm;
/// Between two of the engine's frames: sixty a second.
const FRAME: Duration = Duration::from_micros(16_667);

const SHADER: &str = r#"
struct Params { time: f32, aspect: f32, _pad: vec2<f32> }
@group(0) @binding(0) var<uniform> params: Params;

struct Out {
  @builtin(position) position: vec4<f32>,
  @location(0) at: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> Out {
  var corners = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
  var out: Out;
  out.position = vec4(corners[index], 0.0, 1.0);
  out.at = corners[index];
  return out;
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
  let p = vec2(in.at.x * params.aspect, in.at.y);
  let turned = atan2(p.y, p.x) + params.time * 0.8;
  let rings = 0.5 + 0.5 * sin(length(p) * 18.0 - params.time * 3.0 + sin(turned * 3.0));
  let warm = vec3(0.98, 0.55, 0.35);
  let cool = vec3(0.30, 0.45, 0.95);
  return vec4(mix(cool, warm, rings) * (1.0 - 0.35 * length(p)), 1.0);
}
"#;

/// An engine that draws while this is kept, and the frames it draws into. It stops when this is dropped.
pub struct Engine {
  pub frames: SharedFrames,
  /// How many frames it has shown, for the page to say.
  pub shown: Arc<AtomicU32>,
  stop: Arc<AtomicBool>,
}

impl Drop for Engine {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Release);
  }
}

/// Starts the engine. It draws once lurq says which card it draws on, and a window has drawn the box.
pub fn start() -> Engine {
  let frames = SharedFrames::new();
  let (stop, shown) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
  let (for_engine, stopped, counted) = (frames.clone(), stop.clone(), shown.clone());
  let _ = std::thread::Builder::new()
    .name("gallery-wgpu30-engine".to_owned())
    .spawn(move || run(&for_engine, &stopped, &counted));
  Engine { frames, shown, stop }
}

/// What the engine made on its device.
struct Made {
  device: engine_wgpu::Device,
  queue: engine_wgpu::Queue,
  pipeline: engine_wgpu::RenderPipeline,
  params: engine_wgpu::Buffer,
  bind_group: engine_wgpu::BindGroup,
  /// lurq's textures it opened, by their set and number in it.
  opened: HashMap<(u64, usize), engine_wgpu::TextureView>,
  /// lurq's fence, opened, by its handle.
  fence: Option<(isize, ID3D12Fence)>,
  signalled: u64,
}

fn run(frames: &SharedFrames, stop: &AtomicBool, shown: &AtomicU32) {
  let start = Instant::now();
  let mut made: Option<Made> = None;
  while !stop.load(Ordering::Acquire) {
    std::thread::sleep(FRAME);
    let Some(card) = frames.adapter() else {
      continue;
    };
    if made.is_none() {
      made = on(card);
    }
    let (Some(made), Some(frame)) = (made.as_mut(), frames.acquire()) else {
      continue;
    };
    if made.draw(frame, start.elapsed().as_secs_f32()) {
      shown.fetch_add(1, Ordering::Relaxed);
    }
  }
}

/// A device of wgpu 30 on the card lurq draws on, under Direct3D 12, and what draws the rings.
fn on(card: (u32, i32)) -> Option<Made> {
  let mut described = engine_wgpu::InstanceDescriptor::new_without_display_handle();
  described.backends = engine_wgpu::Backends::DX12;
  let instance = engine_wgpu::Instance::new(described);
  let (device, queue) = pollster::block_on(instance.enumerate_adapters(engine_wgpu::Backends::DX12))
    .into_iter()
    .find_map(|adapter| {
      let (device, queue) =
        pollster::block_on(adapter.request_device(&engine_wgpu::DeviceDescriptor::default())).ok()?;
      // SAFETY: the device's own handle is read.
      let luid = unsafe { device.as_hal::<engine_wgpu::hal::api::Dx12>() }
        .map(|hal| unsafe { hal.raw_device().GetAdapterLuid() })?;
      ((luid.LowPart, luid.HighPart) == card).then_some((device, queue))
    })?;
  let shader = device.create_shader_module(engine_wgpu::ShaderModuleDescriptor {
    label: Some("wgpu 30 rings"),
    source: engine_wgpu::ShaderSource::Wgsl(SHADER.into()),
  });
  let params = device.create_buffer(&engine_wgpu::BufferDescriptor {
    label: None,
    size: 16,
    usage: engine_wgpu::BufferUsages::UNIFORM | engine_wgpu::BufferUsages::COPY_DST,
    mapped_at_creation: false,
  });
  let layout = device.create_bind_group_layout(&engine_wgpu::BindGroupLayoutDescriptor {
    label: None,
    entries: &[engine_wgpu::BindGroupLayoutEntry {
      binding: 0,
      visibility: engine_wgpu::ShaderStages::FRAGMENT,
      ty: engine_wgpu::BindingType::Buffer {
        ty: engine_wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
      },
      count: None,
    }],
  });
  let bind_group = device.create_bind_group(&engine_wgpu::BindGroupDescriptor {
    label: None,
    layout: &layout,
    entries: &[engine_wgpu::BindGroupEntry {
      binding: 0,
      resource: params.as_entire_binding(),
    }],
  });
  let pipeline_layout = device.create_pipeline_layout(&engine_wgpu::PipelineLayoutDescriptor {
    label: None,
    bind_group_layouts: &[Some(&layout)],
    immediate_size: 0,
  });
  let pipeline = device.create_render_pipeline(&engine_wgpu::RenderPipelineDescriptor {
    label: Some("wgpu 30 rings"),
    layout: Some(&pipeline_layout),
    vertex: engine_wgpu::VertexState {
      module: &shader,
      entry_point: Some("vs_main"),
      compilation_options: Default::default(),
      buffers: &[],
    },
    fragment: Some(engine_wgpu::FragmentState {
      module: &shader,
      entry_point: Some("fs_main"),
      compilation_options: Default::default(),
      targets: &[Some(FORMAT.into())],
    }),
    primitive: Default::default(),
    depth_stencil: None,
    multisample: Default::default(),
    multiview_mask: None,
    cache: None,
  });
  Some(Made {
    device,
    queue,
    pipeline,
    params,
    bind_group,
    opened: HashMap::new(),
    fence: None,
    signalled: 0,
  })
}

impl Made {
  /// lurq's texture `frame` as a view of this device, opened by its handle the first time.
  fn view_of(&mut self, frame: &SharedFrame) -> Option<engine_wgpu::TextureView> {
    self.opened.retain(|(set, _), _| *set == frame.set());
    if let Some(view) = self.opened.get(&(frame.set(), frame.index())) {
      return Some(view.clone());
    }
    let (width, height) = frame.size();
    let size = engine_wgpu::Extent3d {
      width,
      height,
      depth_or_array_layers: 1,
    };
    // SAFETY: the handle is of a shared texture of Direct3D 11 of this format and size, which lurq keeps open as long
    // as its set; Direct3D 12 opens it as a resource of this device.
    let texture = unsafe {
      let hal = self.device.as_hal::<engine_wgpu::hal::api::Dx12>()?;
      let mut resource: Option<ID3D12Resource> = None;
      hal
        .raw_device()
        .OpenSharedHandle(HANDLE(frame.handle() as _), &mut resource)
        .ok()?;
      let raw = engine_wgpu::hal::dx12::Device::texture_from_raw(
        resource?,
        FORMAT,
        engine_wgpu::TextureDimension::D2,
        size,
        1,
        1,
      );
      drop(hal);
      self.device.create_texture_from_hal::<engine_wgpu::hal::api::Dx12>(
        raw,
        &engine_wgpu::TextureDescriptor {
          label: Some("lurq's shared texture"),
          size,
          mip_level_count: 1,
          sample_count: 1,
          dimension: engine_wgpu::TextureDimension::D2,
          format: FORMAT,
          usage: engine_wgpu::TextureUsages::RENDER_ATTACHMENT,
          view_formats: &[],
        },
        engine_wgpu::TextureUses::UNINITIALIZED,
      )
    };
    let view = texture.create_view(&Default::default());
    self.opened.insert((frame.set(), frame.index()), view.clone());
    Some(view)
  }

  /// lurq's fence, opened by its handle on this device the first time.
  fn fence_of(&mut self, frame: &SharedFrame) -> Option<ID3D12Fence> {
    if let Some((handle, fence)) = &self.fence
      && *handle == frame.fence()
    {
      return Some(fence.clone());
    }
    // SAFETY: the handle is of a shared fence, which lurq keeps open.
    let fence = unsafe {
      let hal = self.device.as_hal::<engine_wgpu::hal::api::Dx12>()?;
      let mut fence: Option<ID3D12Fence> = None;
      hal
        .raw_device()
        .OpenSharedHandle(HANDLE(frame.fence() as _), &mut fence)
        .ok()?;
      fence?
    };
    self.fence = Some((frame.fence(), fence.clone()));
    Some(fence)
  }

  /// Draws the rings at `time` into `frame`, and shows it once the queue has drawn it. Whether it was shown.
  fn draw(&mut self, frame: SharedFrame, time: f32) -> bool {
    let (Some(view), Some(fence)) = (self.view_of(&frame), self.fence_of(&frame)) else {
      return false;
    };
    let (width, height) = frame.size();
    let params = [time, width as f32 / height.max(1) as f32, 0.0, 0.0];
    let bytes: Vec<u8> = params.iter().flat_map(|value| value.to_le_bytes()).collect();
    self.queue.write_buffer(&self.params, 0, &bytes);
    let mut encoder = self.device.create_command_encoder(&Default::default());
    {
      let mut pass = encoder.begin_render_pass(&engine_wgpu::RenderPassDescriptor {
        label: Some("wgpu 30 rings"),
        color_attachments: &[Some(engine_wgpu::RenderPassColorAttachment {
          view: &view,
          depth_slice: None,
          resolve_target: None,
          ops: engine_wgpu::Operations {
            load: engine_wgpu::LoadOp::Clear(engine_wgpu::Color::BLACK),
            store: engine_wgpu::StoreOp::Store,
          },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
      });
      pass.set_pipeline(&self.pipeline);
      pass.set_bind_group(0, &self.bind_group, &[]);
      pass.draw(0..3, 0..1);
    }
    self.queue.submit([encoder.finish()]);
    self.signalled += 1;
    // SAFETY: the queue's own handle signals a fence of this device's.
    let signalled = unsafe {
      self
        .queue
        .as_hal::<engine_wgpu::hal::api::Dx12>()
        .is_some_and(|queue| queue.as_raw().Signal(&fence, self.signalled).is_ok())
    };
    if signalled {
      frame.present_at(self.signalled);
    }
    signalled
  }
}
