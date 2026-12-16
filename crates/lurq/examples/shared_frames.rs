//! Drawing with a renderer of your own, of another version of wgpu than lurq's: a triangle an engine draws with
//! wgpu 30 on a device of its own, on a thread of its own, into the textures lurq shares with it, shown by a
//! `GpuViewport` that lurq (on wgpu 31) lays out and draws. Nothing of one wgpu is a type of the other: the engine
//! opens each texture by the handle Windows shares it by. Resize the window: the textures follow the box.
//!
//! The guide is `docs/src/content/docs/gpu-viewport.md`. Windows only.
//!
//! cargo run -p lurq --example shared_frames --features winit,wgpu,image

#[cfg(not(windows))]
fn main() {
  eprintln!("shared frames are made on Windows alone");
}

#[cfg(windows)]
fn main() {
  windows_only::main();
}

#[cfg(windows)]
mod windows_only {
  use std::{
    collections::HashMap,
    sync::{
      Arc,
      atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
  };

  use lurq::{
    app::{
      App, Tree,
      component::{Component, DevtoolsInspectable},
      ctx::Ctx,
      wgpu_render::WgpuRenderEngine,
      winit_shell::WinitWindow,
    },
    components::{Column, GpuViewport, Text},
    images::{SharedFrame, SharedFrames},
    node::{Element, dimension::Dimension},
  };
  // The engine's wgpu: another version than `lurq::wgpu`, and other types.
  use wgpu30 as engine_wgpu;
  use windows::Win32::{
    Foundation::HANDLE,
    Graphics::Direct3D12::{ID3D12Fence, ID3D12Resource},
  };

  /// The format lurq makes the textures in. Its bytes are a screen's, encoded as a picture's colors are: the
  /// shader writes such colors.
  const FORMAT: engine_wgpu::TextureFormat = engine_wgpu::TextureFormat::Bgra8Unorm;
  /// Between two of the engine's frames: sixty a second.
  const FRAME: Duration = Duration::from_micros(16_667);

  const SHADER: &str = r#"
struct Params { angle: f32, aspect: f32, _pad: vec2<f32> }
@group(0) @binding(0) var<uniform> params: Params;

struct Out {
  @builtin(position) position: vec4<f32>,
  @location(0) color: vec3<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> Out {
  var corners = array<vec2<f32>, 3>(vec2(0.0, 0.7), vec2(-0.6, -0.5), vec2(0.6, -0.5));
  var colors = array<vec3<f32>, 3>(vec3(1.0, 0.45, 0.35), vec3(0.4, 0.85, 0.5), vec3(0.35, 0.55, 1.0));
  let p = corners[index];
  let c = cos(params.angle);
  let s = sin(params.angle);
  var out: Out;
  out.position = vec4((p.x * c - p.y * s) / params.aspect, p.x * s + p.y * c, 0.0, 1.0);
  out.color = colors[index];
  return out;
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
  return vec4(in.color, 1.0);
}
"#;

  /// The frames, shared by the UI and the engine.
  #[derive(Clone)]
  struct Scene {
    frames: SharedFrames,
  }

  impl PartialEq for Scene {
    fn eq(&self, other: &Self) -> bool {
      self.frames.image_data().id() == other.frames.image_data().id()
    }
  }

  impl DevtoolsInspectable for Scene {}

  /// The window's content: the viewport, as large as the window leaves it, and a line under it.
  struct Viewer {
    scene: Scene,
  }

  impl Component for Viewer {
    type Props = Scene;

    fn create(ctx: &mut Ctx) -> Self {
      Self {
        scene: ctx.props::<Scene>().clone(),
      }
    }

    fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
      Column::new()
        .width(Dimension::Pct(100.0))
        .height(Dimension::Pct(100.0))
        .padding(24.0)
        .spacing(12.0)
        .child(
          GpuViewport::shared(&self.scene.frames)
            .width(Dimension::Pct(100.0))
            .flex(1.0)
            .rounded(8.0),
        )
        .child(Text::new(
          "Drawn by wgpu 30 on a device of its own; lurq draws with wgpu 31. Resize the window.",
        ))
    }
  }

  /// What the engine made on its device.
  struct Engine {
    device: engine_wgpu::Device,
    queue: engine_wgpu::Queue,
    pipeline: engine_wgpu::RenderPipeline,
    params: engine_wgpu::Buffer,
    bind_group: engine_wgpu::BindGroup,
    /// The textures of lurq's it opened, by their set and number in it.
    opened: HashMap<(u64, usize), engine_wgpu::TextureView>,
    /// lurq's fence, opened, by its handle, and the value it was signalled with last.
    fence: Option<(isize, ID3D12Fence)>,
    signalled: u64,
  }

  /// The engine's device on the card lurq draws on: wgpu 30's own, under Direct3D 12.
  fn engine_on(card: (u32, i32)) -> Option<Engine> {
    let mut described = engine_wgpu::InstanceDescriptor::new_without_display_handle();
    described.backends = engine_wgpu::Backends::DX12;
    let instance = engine_wgpu::Instance::new(described);
    let adapters = pollster::block_on(instance.enumerate_adapters(engine_wgpu::Backends::DX12));
    let (device, queue) = adapters.into_iter().find_map(|adapter| {
      let (device, queue) =
        pollster::block_on(adapter.request_device(&engine_wgpu::DeviceDescriptor::default())).ok()?;
      // SAFETY: the device's own handle is read.
      let luid = unsafe { device.as_hal::<engine_wgpu::hal::api::Dx12>() }
        .map(|hal| unsafe { hal.raw_device().GetAdapterLuid() })?;
      ((luid.LowPart, luid.HighPart) == card).then_some((device, queue))
    })?;
    let shader = device.create_shader_module(engine_wgpu::ShaderModuleDescriptor {
      label: Some("engine triangle"),
      source: engine_wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let params = device.create_buffer(&engine_wgpu::BufferDescriptor {
      label: Some("engine params"),
      size: 16,
      usage: engine_wgpu::BufferUsages::UNIFORM | engine_wgpu::BufferUsages::COPY_DST,
      mapped_at_creation: false,
    });
    let layout = device.create_bind_group_layout(&engine_wgpu::BindGroupLayoutDescriptor {
      label: None,
      entries: &[engine_wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: engine_wgpu::ShaderStages::VERTEX,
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
      label: Some("engine triangle"),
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
    Some(Engine {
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

  impl Engine {
    /// lurq's texture `frame` as a view of this device, opened by its handle the first time it is given.
    fn view_of(&mut self, frame: &SharedFrame) -> Option<engine_wgpu::TextureView> {
      // A texture of a new set: those of the sets before are lurq's to let go of.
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
      // SAFETY: the handle is of a shared texture of Direct3D 11 of this format and size, which lurq keeps open as
      // long as its set; Direct3D 12 opens it as a resource of this device.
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

    /// Draws the triangle turned by `angle` into `frame`, and shows it once the card has drawn it.
    fn draw(&mut self, frame: SharedFrame, angle: f32) {
      let (Some(view), Some(fence)) = (self.view_of(&frame), self.fence_of(&frame)) else {
        return;
      };
      let (width, height) = frame.size();
      let params = [angle, width as f32 / height.max(1) as f32, 0.0, 0.0];
      let bytes: Vec<u8> = params.iter().flat_map(|value| value.to_le_bytes()).collect();
      self.queue.write_buffer(&self.params, 0, &bytes);
      let mut encoder = self.device.create_command_encoder(&Default::default());
      {
        let mut pass = encoder.begin_render_pass(&engine_wgpu::RenderPassDescriptor {
          label: Some("engine triangle"),
          color_attachments: &[Some(engine_wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: engine_wgpu::Operations {
              load: engine_wgpu::LoadOp::Clear(engine_wgpu::Color {
                r: 0.07,
                g: 0.08,
                b: 0.12,
                a: 1.0,
              }),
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
      // The queue signals lurq's fence after the drawing, and lurq shows the frame once it is signalled: nothing
      // here waits for the card.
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
    }
  }

  /// The engine's thread: it draws a frame each sixtieth of a second into a texture lurq gives it, until `stop`.
  fn run_engine(frames: SharedFrames, stop: Arc<AtomicBool>) {
    let start = Instant::now();
    let mut engine: Option<Engine> = None;
    while !stop.load(Ordering::Acquire) {
      std::thread::sleep(FRAME);
      // lurq says which card it draws on once its renderer has started; the engine's device is of that card.
      let Some(card) = frames.adapter() else {
        continue;
      };
      if engine.is_none() {
        engine = engine_on(card);
      }
      let (Some(engine), Some(frame)) = (engine.as_mut(), frames.acquire()) else {
        continue;
      };
      engine.draw(frame, start.elapsed().as_secs_f32());
    }
  }

  pub fn main() {
    let scene = Scene {
      frames: SharedFrames::new(),
    };
    let stop = Arc::new(AtomicBool::new(false));
    let engine = {
      let (frames, stop) = (scene.frames.clone(), stop.clone());
      std::thread::spawn(move || run_engine(frames, stop))
    };
    let mut app = App::new();
    let mut tree = Tree::new();
    // lurq's own renderer, on wgpu 31. lurq's `dx12` renderer draws shared frames too.
    tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
    tree.mount_root::<Viewer>(&mut app, scene);
    WinitWindow::new(app, tree)
      .with_size(640, 480)
      .with_title("Shared frames")
      .run();
    stop.store(true, Ordering::Release);
    let _ = engine.join();
  }
}
