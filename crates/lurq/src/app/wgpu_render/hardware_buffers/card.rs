//! What is made of Vulkan's to read a buffer of the system's (`AHardwareBuffer`) into a texture of wgpu's.
//!
//! A decoder's buffer is of a format only the driver knows (`VkExternalFormatANDROID`), and such an image is read
//! through a sampler that is part of the pipeline's layout and has the conversion in it. wgpu has neither, so the
//! reading is a pass of its own here: a triangle over a texture of wgpu's, which the renderer then draws as it
//! draws any image. What the renderer does with a picture (its corners, its clips, its colors) is not done twice.

use std::sync::Arc;

use ash::{
  android::external_memory_android_hardware_buffer as hardware_buffer, ext::queue_family_foreign, prelude::VkResult, vk,
};
use wgpu::hal::{self, api::Vulkan};

use super::kept::Part;
use crate::images::{HardwareBuffer, YuvColors, YuvMatrix};

/// The texture's format: the bytes are encoded as a screen's are, as those of a frame in two planes are after its
/// conversion.
const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const TARGET_FORMAT_RAW: vk::Format = vk::Format::R8G8B8A8_UNORM;

/// A set with one such sampler may take a descriptor for each plane of the image, and the driver says of no format
/// of its own how many: Vulkan's formats have three planes at most.
const DESCRIPTORS: u32 = 4;

const WHOLE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
  aspect_mask: vk::ImageAspectFlags::COLOR,
  base_mip_level: 0,
  level_count: 1,
  base_array_layer: 0,
  layer_count: 1,
};

/// The uses of a buffer the card goes by (`AHardwareBuffer_UsageFlags`): a shader reads it, and what is in it is
/// protected and never leaves the protected memory.
const READ_BY_SHADERS: u64 = 1 << 8;
const PROTECTED: u64 = 1 << 14;

/// The device the renderer draws with, as Vulkan's.
pub(super) struct Card {
  raw: ash::Device,
  buffers: hardware_buffer::Device,
  memory: vk::PhysicalDeviceMemoryProperties,
  /// The queue family the renderer draws with, and the one a buffer is taken over from and given back to.
  family: u32,
  outside: u32,
  /// Keeps the device: everything that is made of it here is destroyed before it.
  device: wgpu::Device,
}

impl Card {
  /// `None` where `device` is not one of Vulkan's.
  pub(super) fn of(device: &wgpu::Device) -> Option<Arc<Self>> {
    // SAFETY: the device is read, and kept in this.
    let hal = unsafe { device.as_hal::<Vulkan>() }?;
    let instance = hal.shared_instance().raw_instance();
    let foreign = hal.enabled_device_extensions().contains(&queue_family_foreign::NAME);
    let raw = hal.raw_device().clone();
    Some(Arc::new(Self {
      buffers: hardware_buffer::Device::new(instance, &raw),
      raw,
      // SAFETY: the card is the one of this instance the device was made of.
      memory: unsafe { instance.get_physical_device_memory_properties(hal.raw_physical_device()) },
      family: hal.queue_family_index(),
      outside: if foreign {
        vk::QUEUE_FAMILY_FOREIGN_EXT
      } else {
        vk::QUEUE_FAMILY_EXTERNAL
      },
      device: device.clone(),
    }))
  }

  /// An encoder for the reading of frames alone: wgpu's own commands and Vulkan's are not mixed in one.
  pub(super) fn encoder(&self) -> wgpu::CommandEncoder {
    self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
      label: Some("lurq_hardware_buffers"),
    })
  }

  /// What the driver says of `buffer`. An error where it does not take it, or it is no frame of gray and color.
  ///
  /// A [`Said`] is had from here alone, so whatever is made with one is made for a buffer [`readable`] let through.
  pub(super) fn look_at(&self, buffer: &HardwareBuffer) -> Result<Said, String> {
    readable(buffer.usage(), buffer.layers())?;
    let mut format = vk::AndroidHardwareBufferFormatPropertiesANDROID::default();
    let mut said = vk::AndroidHardwareBufferPropertiesANDROID::default().push_next(&mut format);
    // SAFETY: the buffer is held for the call, and the device has the extension. The buffer is for a shader to read
    // (`GPU_SAMPLED_IMAGE`), one of the uses by the card of which Vulkan wants at least one here.
    unsafe {
      self
        .buffers
        .get_android_hardware_buffer_properties(buffer.as_ptr().cast(), &mut said)
    }
    .map_err(|error| format!("the driver does not know the buffer: {error}"))?;
    let (size, memory_types) = (said.allocation_size, said.memory_type_bits);
    if format.external_format == 0 || !is_gray_and_color(format.format) {
      return Err(format!(
        "the buffer is of the format {:?}, which is no frame of gray and color",
        format.format
      ));
    }
    let taken = self.device.limits().max_texture_dimension_2d;
    let (width, height) = buffer.size();
    if width.max(height) > taken {
      return Err(format!(
        "the buffer of {width} by {height} is larger than the {taken} a texture may be"
      ));
    }
    let mixes = vk::FormatFeatureFlags::SAMPLED_IMAGE_YCBCR_CONVERSION_LINEAR_FILTER
      | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR;
    let components = format.sampler_ycbcr_conversion_components;
    Ok(Said {
      size,
      memory_types,
      external_format: format.external_format,
      components: [components.r, components.g, components.b, components.a],
      chroma: [format.suggested_x_chroma_offset, format.suggested_y_chroma_offset],
      filtered: format.format_features.contains(mixes),
    })
  }

  /// A type of memory of `allowed`, on the card itself where there is one.
  fn memory_type(&self, allowed: u32) -> Result<u32, String> {
    let types = &self.memory.memory_types[..self.memory.memory_type_count as usize];
    (0_u32..)
      .zip(types)
      .filter(|(index, _)| allowed & (1 << index) != 0)
      .max_by_key(|(index, one)| {
        let near = one.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL);
        (near, std::cmp::Reverse(*index))
      })
      .map(|(index, _)| index)
      .ok_or_else(|| "the card has no memory of the kind asked for".to_owned())
  }
}

/// Whether a buffer of this `usage`, with so many `layers`, may be handed to Vulkan as the image that is made of it
/// here: one picture a shader samples, in memory that is not protected. Vulkan takes it for granted that the image,
/// its memory and the buffer agree in this, and says nothing where they do not.
pub(super) fn readable(usage: u64, layers: u32) -> Result<(), String> {
  if usage & READ_BY_SHADERS == 0 {
    return Err("the buffer was not made for a shader to read (GPU_SAMPLED_IMAGE)".to_owned());
  }
  if usage & PROTECTED != 0 {
    return Err("the buffer is protected (PROTECTED_CONTENT), and the device is not".to_owned());
  }
  if layers != 1 {
    return Err(format!(
      "the buffer has {layers} layers, and a frame is in one of one layer"
    ));
  }
  Ok(())
}

/// Whether `format`, Vulkan's own name for a buffer's format, is one of gray and color, or there is no such name, as
/// there is none for most of them. A buffer of red, green and blue has a name, and is read another way.
fn is_gray_and_color(format: vk::Format) -> bool {
  let known = vk::Format::G8B8G8R8_422_UNORM.as_raw()..=vk::Format::G16_B16_R16_3PLANE_444_UNORM.as_raw();
  let two_planes = vk::Format::G8_B8R8_2PLANE_444_UNORM.as_raw()..=vk::Format::G16_B16R16_2PLANE_444_UNORM.as_raw();
  format == vk::Format::UNDEFINED || known.contains(&format.as_raw()) || two_planes.contains(&format.as_raw())
}

/// What the driver says of a buffer.
pub(super) struct Said {
  size: vk::DeviceSize,
  memory_types: u32,
  external_format: u64,
  components: [vk::ComponentSwizzle; 4],
  chroma: [vk::ChromaLocation; 2],
  filtered: bool,
}

impl Said {
  /// How a buffer of this format, with frames of `colors`, is read. The driver suggests colors too, and they are not
  /// taken: it was seen to suggest BT.601 of the full range for frames of BT.709 of the video range.
  pub(super) fn conversion(&self, colors: YuvColors) -> Conversion {
    Conversion {
      external_format: self.external_format,
      components: self.components,
      chroma: self.chroma,
      filtered: self.filtered,
      colors,
    }
  }
}

/// A way to read: all that a [`Converter`] is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Conversion {
  external_format: u64,
  components: [vk::ComponentSwizzle; 4],
  chroma: [vk::ChromaLocation; 2],
  /// Whether the samples of color between two are mixed of them. Not every format can be.
  filtered: bool,
  colors: YuvColors,
}

/// Something of the device's, destroyed when this is dropped.
///
/// Whoever holds one that work of the card's uses holds it until the work is done: see `leases`.
struct Owned<H: Copy> {
  handle: H,
  destroy: unsafe fn(&ash::Device, H),
  card: Arc<Card>,
}

impl<H: Copy> Owned<H> {
  /// `made` of `card`, to be destroyed by `destroy`; `what` names it in the error.
  fn new(card: &Arc<Card>, what: &str, made: VkResult<H>, destroy: unsafe fn(&ash::Device, H)) -> Result<Self, String> {
    let handle = made.map_err(|error| format!("the driver made no {what}: {error}"))?;
    Ok(Self {
      handle,
      destroy,
      card: Arc::clone(card),
    })
  }
}

impl<H: Copy> Owned<H> {
  /// The handle, which somebody else destroys from here on.
  fn give_away(mut self) -> H {
    self.destroy = |_, _| {};
    self.handle
  }
}

unsafe fn destroy_image(raw: &ash::Device, image: vk::Image) {
  // SAFETY: the caller's.
  unsafe { raw.destroy_image(image, None) };
}

unsafe fn destroy_view(raw: &ash::Device, view: vk::ImageView) {
  // SAFETY: the caller's.
  unsafe { raw.destroy_image_view(view, None) };
}

unsafe fn free(raw: &ash::Device, memory: vk::DeviceMemory) {
  // SAFETY: the caller's.
  unsafe { raw.free_memory(memory, None) };
}

/// An image of one picture, `width` by `height`.
fn image_info<'a>(width: u32, height: u32) -> vk::ImageCreateInfo<'a> {
  vk::ImageCreateInfo::default()
    .image_type(vk::ImageType::TYPE_2D)
    .extent(vk::Extent3D {
      width,
      height,
      depth: 1,
    })
    .mip_levels(1)
    .array_layers(1)
    .samples(vk::SampleCountFlags::TYPE_1)
    .tiling(vk::ImageTiling::OPTIMAL)
}

fn view_info<'a>(image: vk::Image) -> vk::ImageViewCreateInfo<'a> {
  vk::ImageViewCreateInfo::default()
    .image(image)
    .view_type(vk::ImageViewType::TYPE_2D)
    .subresource_range(WHOLE)
}

impl<H: Copy> Drop for Owned<H> {
  fn drop(&mut self) {
    // SAFETY: the handle is of this device, which `card` keeps, and is destroyed once; no work of the card's uses
    // it any more, by the rule above.
    unsafe { (self.destroy)(&self.card.raw, self.handle) };
  }
}

/// The pass every buffer is read in: what is in the texture before is not kept, and what is in it after is what the
/// renderer's passes read.
pub(super) struct Pass(Owned<vk::RenderPass>);

impl Pass {
  pub(super) fn new(card: &Arc<Card>) -> Result<Self, String> {
    let attachments = [vk::AttachmentDescription::default()
      .format(TARGET_FORMAT_RAW)
      .samples(vk::SampleCountFlags::TYPE_1)
      .load_op(vk::AttachmentLoadOp::DONT_CARE)
      .store_op(vk::AttachmentStoreOp::STORE)
      .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
      .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
      .initial_layout(vk::ImageLayout::UNDEFINED)
      .final_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
    let colors = [vk::AttachmentReference::default()
      .attachment(0)
      .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
    let subpasses = [vk::SubpassDescription::default()
      .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
      .color_attachments(&colors)];
    // wgpu knows nothing of this pass, so what orders it among the renderer's is said here: it begins when the
    // passes before have read the texture, and those after read it when it is written.
    let (read, write) = (
      vk::PipelineStageFlags::FRAGMENT_SHADER,
      vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
    );
    let dependencies = [
      vk::SubpassDependency::default()
        .src_subpass(vk::SUBPASS_EXTERNAL)
        .dst_subpass(0)
        .src_stage_mask(read)
        .dst_stage_mask(write)
        .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE),
      vk::SubpassDependency::default()
        .src_subpass(0)
        .dst_subpass(vk::SUBPASS_EXTERNAL)
        .src_stage_mask(write)
        .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
        .dst_stage_mask(read)
        .dst_access_mask(vk::AccessFlags::SHADER_READ),
    ];
    let info = vk::RenderPassCreateInfo::default()
      .attachments(&attachments)
      .subpasses(&subpasses)
      .dependencies(&dependencies);
    // SAFETY: the description is whole, and of a format every card draws to.
    let made = unsafe { card.raw.create_render_pass(&info, None) };
    // SAFETY: called by `Owned` alone.
    Owned::new(card, "render pass", made, |raw, pass| unsafe {
      raw.destroy_render_pass(pass, None)
    })
    .map(Self)
  }
}

/// A sampler with a conversion in it, and the pipeline whose layout it is a part of. The fields are dropped in this
/// order: what is made of another goes before it.
pub(super) struct Converter {
  pipeline: Owned<vk::Pipeline>,
  layout: Owned<vk::PipelineLayout>,
  set_layout: Owned<vk::DescriptorSetLayout>,
  _sampler: Owned<vk::Sampler>,
  converts: Owned<vk::SamplerYcbcrConversion>,
  pass: Arc<Pass>,
  conversion: Conversion,
}

impl Converter {
  pub(super) fn new(card: &Arc<Card>, pass: &Arc<Pass>, conversion: Conversion) -> Result<Self, String> {
    let converts = Self::converts(card, &conversion)?;
    let filter = if conversion.filtered {
      vk::Filter::LINEAR
    } else {
      vk::Filter::NEAREST
    };
    let mut with = vk::SamplerYcbcrConversionInfo::default().conversion(converts.handle);
    // Vulkan has a sampler with a conversion neither repeat nor be sharper at a slant.
    let edge = vk::SamplerAddressMode::CLAMP_TO_EDGE;
    let info = vk::SamplerCreateInfo::default()
      .mag_filter(filter)
      .min_filter(filter)
      .address_mode_u(edge)
      .address_mode_v(edge)
      .address_mode_w(edge)
      .push_next(&mut with);
    // SAFETY: the conversion is there, and the sampler is as one with a conversion has to be.
    let made = unsafe { card.raw.create_sampler(&info, None) };
    // SAFETY: called by `Owned` alone.
    let sampler = Owned::new(card, "sampler", made, |raw, one| unsafe {
      raw.destroy_sampler(one, None)
    })?;

    let samplers = [sampler.handle];
    let bindings = [vk::DescriptorSetLayoutBinding::default()
      .binding(0)
      .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
      .descriptor_count(1)
      .stage_flags(vk::ShaderStageFlags::FRAGMENT)
      .immutable_samplers(&samplers)];
    let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
    // SAFETY: the sampler is there for as long as the layout.
    let made = unsafe { card.raw.create_descriptor_set_layout(&info, None) };
    // SAFETY: called by `Owned` alone.
    let set_layout = Owned::new(card, "layout of a set", made, |raw, one| unsafe {
      raw.destroy_descriptor_set_layout(one, None)
    })?;

    let set_layouts = [set_layout.handle];
    let ranges = [vk::PushConstantRange::default()
      .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
      .size(size_of::<Part>() as u32)];
    let info = vk::PipelineLayoutCreateInfo::default()
      .set_layouts(&set_layouts)
      .push_constant_ranges(&ranges);
    // SAFETY: the layout of the set is there, and what is pushed is less than the 128 bytes every card has.
    let made = unsafe { card.raw.create_pipeline_layout(&info, None) };
    // SAFETY: called by `Owned` alone.
    let layout = Owned::new(card, "layout of a pipeline", made, |raw, one| unsafe {
      raw.destroy_pipeline_layout(one, None)
    })?;

    Ok(Self {
      pipeline: Self::pipeline(card, pass, &layout)?,
      layout,
      set_layout,
      _sampler: sampler,
      converts,
      pass: Arc::clone(pass),
      conversion,
    })
  }

  fn converts(card: &Arc<Card>, conversion: &Conversion) -> Result<Owned<vk::SamplerYcbcrConversion>, String> {
    let mut external = vk::ExternalFormatANDROID::default().external_format(conversion.external_format);
    let [r, g, b, a] = conversion.components;
    let info = vk::SamplerYcbcrConversionCreateInfo::default()
      .format(vk::Format::UNDEFINED)
      .ycbcr_model(match conversion.colors.matrix {
        YuvMatrix::Bt709 => vk::SamplerYcbcrModelConversion::YCBCR_709,
        YuvMatrix::Bt601 => vk::SamplerYcbcrModelConversion::YCBCR_601,
        YuvMatrix::Bt2020 => vk::SamplerYcbcrModelConversion::YCBCR_2020,
      })
      .ycbcr_range(if conversion.colors.full_range {
        vk::SamplerYcbcrRange::ITU_FULL
      } else {
        vk::SamplerYcbcrRange::ITU_NARROW
      })
      .components(vk::ComponentMapping { r, g, b, a })
      .x_chroma_offset(conversion.chroma[0])
      .y_chroma_offset(conversion.chroma[1])
      .chroma_filter(if conversion.filtered {
        vk::Filter::LINEAR
      } else {
        vk::Filter::NEAREST
      })
      .push_next(&mut external);
    // SAFETY: the format is one the driver gave for a buffer, and the filter one it says the format takes.
    let made = unsafe { card.raw.create_sampler_ycbcr_conversion(&info, None) };
    // SAFETY: called by `Owned` alone.
    Owned::new(card, "conversion", made, |raw, one| unsafe {
      raw.destroy_sampler_ycbcr_conversion(one, None)
    })
  }

  fn pipeline(
    card: &Arc<Card>,
    pass: &Pass,
    layout: &Owned<vk::PipelineLayout>,
  ) -> Result<Owned<vk::Pipeline>, String> {
    let vertex = shader(card, include_bytes!("../shaders/hardware_buffer.vert.spv"))?;
    let fragment = shader(card, include_bytes!("../shaders/hardware_buffer.frag.spv"))?;
    let stage = |stage, shader: &Owned<vk::ShaderModule>| {
      vk::PipelineShaderStageCreateInfo::default()
        .stage(stage)
        .module(shader.handle)
        .name(c"main")
    };
    let stages = [
      stage(vk::ShaderStageFlags::VERTEX, &vertex),
      stage(vk::ShaderStageFlags::FRAGMENT, &fragment),
    ];
    let vertices = vk::PipelineVertexInputStateCreateInfo::default();
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport = vk::PipelineViewportStateCreateInfo::default()
      .viewport_count(1)
      .scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default().line_width(1.0);
    let samples = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let written = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&written);
    let told = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&told);
    let info = vk::GraphicsPipelineCreateInfo::default()
      .stages(&stages)
      .vertex_input_state(&vertices)
      .input_assembly_state(&assembly)
      .viewport_state(&viewport)
      .rasterization_state(&raster)
      .multisample_state(&samples)
      .color_blend_state(&blend)
      .dynamic_state(&dynamic)
      .layout(layout.handle)
      .render_pass(pass.0.handle);
    // SAFETY: the shaders, the layout and the pass are there for the call, and agree on what is bound and pushed.
    let made = unsafe {
      card
        .raw
        .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
    };
    // One was asked for: what comes with an error is that one, not made.
    let made = made.map(|made| made[0]).map_err(|(_, error)| error);
    // SAFETY: called by `Owned` alone.
    Owned::new(card, "pipeline", made, |raw, one| unsafe {
      raw.destroy_pipeline(one, None)
    })
  }

  pub(super) fn conversion(&self) -> &Conversion {
    &self.conversion
  }
}

fn shader(card: &Arc<Card>, bytes: &[u8]) -> Result<Owned<vk::ShaderModule>, String> {
  let code = ash::util::read_spv(&mut std::io::Cursor::new(bytes)).map_err(|error| error.to_string())?;
  let info = vk::ShaderModuleCreateInfo::default().code(&code);
  // SAFETY: the code is what the compiler made of the shader next to it.
  let made = unsafe { card.raw.create_shader_module(&info, None) };
  // SAFETY: called by `Owned` alone.
  Owned::new(card, "shader", made, |raw, one| unsafe {
    raw.destroy_shader_module(one, None)
  })
}

/// A buffer opened as an image of Vulkan's, and bound to be read. The fields are dropped in this order.
pub(super) struct Import {
  view: Owned<vk::ImageView>,
  image: Owned<vk::Image>,
  _memory: Owned<vk::DeviceMemory>,
  /// Holds the one set of this buffer's, which goes with it.
  _sets: Owned<vk::DescriptorPool>,
  set: vk::DescriptorSet,
  converter: Arc<Converter>,
  /// Keeps the buffer, whose address is what it is found by.
  _buffer: HardwareBuffer,
}

impl Import {
  /// `buffer`, of which the driver says `said`.
  pub(super) fn new(
    card: &Arc<Card>,
    converter: &Arc<Converter>,
    buffer: &HardwareBuffer,
    said: &Said,
  ) -> Result<Self, String> {
    let (width, height) = buffer.size();
    let mut external = vk::ExternalFormatANDROID::default().external_format(said.external_format);
    let mut from = vk::ExternalMemoryImageCreateInfo::default()
      .handle_types(vk::ExternalMemoryHandleTypeFlags::ANDROID_HARDWARE_BUFFER_ANDROID);
    let info = image_info(width, height)
      .format(vk::Format::UNDEFINED)
      .usage(vk::ImageUsageFlags::SAMPLED)
      .push_next(&mut external)
      .push_next(&mut from);
    // SAFETY: the format is the driver's own for this buffer, and the image is as the buffer is: of its size, of one
    // layer, sampled and not protected, all of which `readable` made sure of before there was a `said`.
    let image = Owned::new(
      card,
      "image",
      unsafe { card.raw.create_image(&info, None) },
      destroy_image,
    )?;

    let mut imported = vk::ImportAndroidHardwareBufferInfoANDROID::default().buffer(buffer.as_ptr().cast());
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image.handle);
    let info = vk::MemoryAllocateInfo::default()
      .allocation_size(said.size)
      .memory_type_index(card.memory_type(said.memory_types)?)
      .push_next(&mut imported)
      .push_next(&mut dedicated);
    // SAFETY: the buffer is held, and the size and the type of the memory are what the driver said of it. The image
    // the memory is for has the buffer's size and its one layer, is sampled as the buffer may be
    // (`GPU_SAMPLED_IMAGE`), and neither is protected (`PROTECTED_CONTENT`): `readable`. Vulkan holds the buffer too
    // from here on.
    let memory = Owned::new(
      card,
      "memory of the buffer",
      unsafe { card.raw.allocate_memory(&info, None) },
      free,
    )?;
    // SAFETY: the memory was allocated for this image, which is bound once.
    unsafe { card.raw.bind_image_memory(image.handle, memory.handle, 0) }
      .map_err(|error| format!("the driver does not bind the buffer: {error}"))?;

    let mut with = vk::SamplerYcbcrConversionInfo::default().conversion(converter.converts.handle);
    let info = view_info(image.handle)
      .format(vk::Format::UNDEFINED)
      .push_next(&mut with);
    // SAFETY: the image is bound, and the conversion is of its format.
    let made = unsafe { card.raw.create_image_view(&info, None) };
    let view = Owned::new(card, "view", made, destroy_view)?;

    let sizes = [vk::DescriptorPoolSize::default()
      .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
      .descriptor_count(DESCRIPTORS)];
    let info = vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes);
    // SAFETY: the sizes are there for the call.
    let made = unsafe { card.raw.create_descriptor_pool(&info, None) };
    // SAFETY: called by `Owned` alone.
    let sets = Owned::new(card, "pool of sets", made, |raw, one| unsafe {
      raw.destroy_descriptor_pool(one, None)
    })?;
    let layouts = [converter.set_layout.handle];
    let info = vk::DescriptorSetAllocateInfo::default()
      .descriptor_pool(sets.handle)
      .set_layouts(&layouts);
    // SAFETY: the pool and the layout are there.
    let set = unsafe { card.raw.allocate_descriptor_sets(&info) }
      .ok()
      .and_then(|sets| sets.first().copied())
      .ok_or("the driver made no set")?;
    let images = [vk::DescriptorImageInfo::default()
      .image_view(view.handle)
      .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
    let write = vk::WriteDescriptorSet::default()
      .dst_set(set)
      .dst_binding(0)
      .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
      .image_info(&images);
    // SAFETY: the set is new, so nothing reads it; the sampler is its layout's.
    unsafe { card.raw.update_descriptor_sets(&[write], &[]) };

    Ok(Self {
      view,
      image,
      _memory: memory,
      _sets: sets,
      set,
      converter: Arc::clone(converter),
      _buffer: buffer.clone(),
    })
  }

  /// Whether the card mixes neighbouring samples when it reads the buffer.
  pub(super) fn is_filtered(&self) -> bool {
    self.converter.conversion.filtered
  }

  /// Has `encoder`, which is to hold nothing of wgpu's own, read the part `part` of the buffer into `target`. Both
  /// are to be held until the card has done it.
  pub(super) fn read_into(
    &self,
    target: &Target,
    part: &Part,
    encoder: &mut wgpu::CommandEncoder,
  ) -> Result<(), String> {
    let card = &self.view.card;
    // SAFETY: the commands are whole: a barrier, a pass that is begun and ended, a barrier. What they use is there
    // until the card has done them, by the caller.
    unsafe {
      encoder.as_hal_mut::<Vulkan, _, _>(|encoder| {
        let commands = encoder.ok_or("the encoder is not of Vulkan's")?.raw_handle();
        self.take_over(card, commands);
        self.draw(card, commands, target, part);
        self.give_back(card, commands);
        Ok(())
      })
    }
  }

  /// The buffer is the renderer's to read: what the decoder wrote is seen from here on. It is in `GENERAL`, which is
  /// the layout Vulkan has for a frame that comes from outside.
  unsafe fn take_over(&self, card: &Card, commands: vk::CommandBuffer) {
    let barrier = vk::ImageMemoryBarrier::default()
      .image(self.image.handle)
      .subresource_range(WHOLE)
      .old_layout(vk::ImageLayout::GENERAL)
      .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
      .src_queue_family_index(card.outside)
      .dst_queue_family_index(card.family)
      .dst_access_mask(vk::AccessFlags::SHADER_READ);
    // SAFETY: the caller's.
    unsafe {
      card.raw.cmd_pipeline_barrier(
        commands,
        vk::PipelineStageFlags::TOP_OF_PIPE,
        vk::PipelineStageFlags::FRAGMENT_SHADER,
        vk::DependencyFlags::empty(),
        &[],
        &[],
        &[barrier],
      )
    };
  }

  /// The buffer is the decoder's again, once the card has read it.
  unsafe fn give_back(&self, card: &Card, commands: vk::CommandBuffer) {
    let barrier = vk::ImageMemoryBarrier::default()
      .image(self.image.handle)
      .subresource_range(WHOLE)
      .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
      .new_layout(vk::ImageLayout::GENERAL)
      .src_queue_family_index(card.family)
      .dst_queue_family_index(card.outside);
    // SAFETY: the caller's.
    unsafe {
      card.raw.cmd_pipeline_barrier(
        commands,
        vk::PipelineStageFlags::FRAGMENT_SHADER,
        vk::PipelineStageFlags::BOTTOM_OF_PIPE,
        vk::DependencyFlags::empty(),
        &[],
        &[],
        &[barrier],
      )
    };
  }

  unsafe fn draw(&self, card: &Card, commands: vk::CommandBuffer, target: &Target, part: &Part) {
    let (width, height) = target.size;
    let area = vk::Rect2D {
      offset: vk::Offset2D::default(),
      extent: vk::Extent2D { width, height },
    };
    let viewport = vk::Viewport {
      x: 0.0,
      y: 0.0,
      width: width as f32,
      height: height as f32,
      min_depth: 0.0,
      max_depth: 1.0,
    };
    let begin = vk::RenderPassBeginInfo::default()
      .render_pass(self.converter.pass.0.handle)
      .framebuffer(target.frame.handle)
      .render_area(area);
    let layout = self.converter.layout.handle;
    let graphics = vk::PipelineBindPoint::GRAPHICS;
    // SAFETY: the caller's; the pipeline, the set and the target were made for this pass and this layout.
    unsafe {
      card
        .raw
        .cmd_begin_render_pass(commands, &begin, vk::SubpassContents::INLINE);
      card
        .raw
        .cmd_bind_pipeline(commands, graphics, self.converter.pipeline.handle);
      card.raw.cmd_set_viewport(commands, 0, &[viewport]);
      card.raw.cmd_set_scissor(commands, 0, &[area]);
      card
        .raw
        .cmd_bind_descriptor_sets(commands, graphics, layout, 0, &[self.set], &[]);
      card.raw.cmd_push_constants(
        commands,
        layout,
        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
        0,
        bytemuck::bytes_of(part),
      );
      card.raw.cmd_draw(commands, 3, 1, 0, 0);
      card.raw.cmd_end_render_pass(commands);
    }
  }
}

/// A texture of wgpu's a picture is read into. The fields are dropped in this order: what Vulkan's pass draws to
/// before the image it is a view of, which is the texture's.
pub(super) struct Target {
  frame: Owned<vk::Framebuffer>,
  _drawn_to: Owned<vk::ImageView>,
  view: wgpu::TextureView,
  /// Keeps the image, with its memory.
  _texture: wgpu::Texture,
  size: (u32, u32),
}

impl Target {
  pub(super) fn new(card: &Arc<Card>, pass: &Pass, (width, height): (u32, u32)) -> Result<Self, String> {
    let (image, memory) = Self::image(card, width, height)?;
    let drawn_to = image.handle;
    let texture = Self::texture(card, (image, memory), width, height)?;
    let info = view_info(drawn_to).format(TARGET_FORMAT_RAW);
    // SAFETY: the image is bound to its memory, and the texture keeps it.
    let made = unsafe { card.raw.create_image_view(&info, None) };
    let drawn_to = Owned::new(card, "view of the target", made, destroy_view)?;
    let attachments = [drawn_to.handle];
    let info = vk::FramebufferCreateInfo::default()
      .render_pass(pass.0.handle)
      .attachments(&attachments)
      .width(width)
      .height(height)
      .layers(1);
    // SAFETY: the view is of the pass's format and of this size.
    let made = unsafe { card.raw.create_framebuffer(&info, None) };
    // SAFETY: called by `Owned` alone.
    let frame = Owned::new(card, "framebuffer", made, |raw, one| unsafe {
      raw.destroy_framebuffer(one, None)
    })?;
    Ok(Self {
      frame,
      _drawn_to: drawn_to,
      view: texture.create_view(&Default::default()),
      _texture: texture,
      size: (width, height),
    })
  }

  /// The image, with memory of its own.
  fn image(card: &Arc<Card>, width: u32, height: u32) -> Result<(Owned<vk::Image>, Owned<vk::DeviceMemory>), String> {
    let info = image_info(width, height)
      .format(TARGET_FORMAT_RAW)
      .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT);
    // SAFETY: every card draws to and reads such an image, and the size is one it takes.
    let image = Owned::new(
      card,
      "target",
      unsafe { card.raw.create_image(&info, None) },
      destroy_image,
    )?;
    // SAFETY: the image is there.
    let needs = unsafe { card.raw.get_image_memory_requirements(image.handle) };
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image.handle);
    let info = vk::MemoryAllocateInfo::default()
      .allocation_size(needs.size)
      .memory_type_index(card.memory_type(needs.memory_type_bits)?)
      .push_next(&mut dedicated);
    // SAFETY: the size and the type are what the image needs.
    let memory = Owned::new(
      card,
      "memory of the target",
      unsafe { card.raw.allocate_memory(&info, None) },
      free,
    )?;
    // SAFETY: the memory was allocated for this image, which is bound once.
    unsafe { card.raw.bind_image_memory(image.handle, memory.handle, 0) }
      .map_err(|error| format!("the driver does not bind the target: {error}"))?;
    Ok((image, memory))
  }

  /// The image as a texture of wgpu's, which has it and its memory from here on.
  fn texture(
    card: &Card,
    (image, memory): (Owned<vk::Image>, Owned<vk::DeviceMemory>),
    width: u32,
    height: u32,
  ) -> Result<wgpu::Texture, String> {
    let size = wgpu::Extent3d {
      width,
      height,
      depth_or_array_layers: 1,
    };
    let label = Some("lurq_hardware_buffer_frame");
    let of_hal = hal::TextureDescriptor {
      label,
      size,
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: TARGET_FORMAT,
      usage: wgpu::TextureUses::RESOURCE,
      memory_flags: hal::MemoryFlags::empty(),
      view_formats: Vec::new(),
      texture_binding_view_dimension: None,
    };
    let of_wgpu = wgpu::TextureDescriptor {
      label,
      size,
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: TARGET_FORMAT,
      usage: wgpu::TextureUsages::TEXTURE_BINDING,
      view_formats: &[],
      texture_binding_view_dimension: None,
    };
    // SAFETY: the image is of this device and as both say, and is given away with its memory. It is said to be read
    // already, and written: the pass that writes it leaves it so, and is submitted before anything reads it.
    unsafe {
      let hal = card.device.as_hal::<Vulkan>().ok_or("the device is not of Vulkan's")?;
      let memory = hal::vulkan::TextureMemory::Dedicated(memory.give_away());
      let texture = hal.texture_from_raw(image.give_away(), &of_hal, None, memory);
      drop(hal);
      Ok(
        card
          .device
          .create_texture_from_hal::<Vulkan>(texture, &of_wgpu, wgpu::TextureUses::RESOURCE, true),
      )
    }
  }

  pub(super) fn view(&self) -> &wgpu::TextureView {
    &self.view
  }

  pub(super) fn size(&self) -> (u32, u32) {
    self.size
  }
}
