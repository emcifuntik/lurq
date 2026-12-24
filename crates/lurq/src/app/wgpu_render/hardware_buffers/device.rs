//! A device that takes the buffers of the system's (`AHardwareBuffer`), which wgpu does not ask for by itself.

use std::ffi::CStr;

use ash::{android::external_memory_android_hardware_buffer as hardware_buffer, ext::queue_family_foreign, vk};
use wgpu::hal::{self, api::Vulkan};

/// A device of `adapter` as `desc` describes it, which also reads `AHardwareBuffer`s. `None` where the card is not
/// drawn with through Vulkan, its driver has not what it takes, or it made none: the caller asks wgpu for one then,
/// and that one draws everything but these.
pub(in super::super) fn request(
  adapter: &wgpu::Adapter,
  desc: &wgpu::DeviceDescriptor<'_>,
) -> Option<(wgpu::Device, wgpu::Queue)> {
  let desc = validated(adapter, desc)?;
  // SAFETY: the adapter of Vulkan's is read, and a device made of it.
  let opened = unsafe { open(&*adapter.as_hal::<Vulkan>()?, &desc) }?;
  // SAFETY: the device was made of this adapter, with the features and the limits of `desc`.
  unsafe { adapter.create_device_from_hal::<Vulkan>(opened, &desc) }
    .inspect_err(|error| eprintln!("lurq: no device that takes hardware buffers: {error}"))
    .ok()
}

/// Says whether `device` draws `images::HardwareBufferFrames`. The extension is asked for by [`request`] alone, and
/// together with the feature it takes; a device the app gave has neither unless the app asked for them so.
pub(in super::super) fn announce(device: &wgpu::Device) {
  crate::images::set_hardware_buffer_frames_drawn(takes_hardware_buffers(device));
}

/// Whether `device` was made with the extension for `AHardwareBuffer`s.
pub(super) fn takes_hardware_buffers(device: &wgpu::Device) -> bool {
  // SAFETY: the list of what the device was made with is read.
  unsafe { device.as_hal::<Vulkan>() }
    .is_some_and(|raw| raw.enabled_device_extensions().contains(&hardware_buffer::NAME))
}

/// `desc` as `wgpu::Adapter::request_device` hands it on: with the features every card of the web's standard has, and
/// with limits that agree with each other. `create_device_from_hal` takes what it is given without a look. `None`
/// where the adapter has not what is asked for, which the plain request says better.
fn validated<'a>(adapter: &wgpu::Adapter, desc: &wgpu::DeviceDescriptor<'a>) -> Option<wgpu::DeviceDescriptor<'a>> {
  let has = adapter.features();
  if !has.contains(desc.required_features) || !desc.required_limits.check_limits(&adapter.limits()) {
    return None;
  }
  let mut desc = desc.clone();
  desc.required_features |= has & wgpu::Features::CORE_FEATURES_AND_LIMITS;
  let limits = &mut desc.required_limits;
  let buffers = limits
    .max_storage_buffers_per_shader_stage
    .max(limits.max_storage_buffers_in_vertex_stage)
    .max(limits.max_storage_buffers_in_fragment_stage);
  limits.max_storage_buffers_per_shader_stage = buffers;
  limits.max_storage_buffers_in_vertex_stage = buffers;
  limits.max_storage_buffers_in_fragment_stage = buffers;
  let textures = limits
    .max_storage_textures_per_shader_stage
    .max(limits.max_storage_textures_in_vertex_stage)
    .max(limits.max_storage_textures_in_fragment_stage);
  limits.max_storage_textures_per_shader_stage = textures;
  limits.max_storage_textures_in_vertex_stage = textures;
  limits.max_storage_textures_in_fragment_stage = textures;
  Some(desc)
}

/// The device of Vulkan's.
///
/// # Safety
///
/// `adapter` has the features and the limits of `desc`.
unsafe fn open(adapter: &hal::vulkan::Adapter, desc: &wgpu::DeviceDescriptor<'_>) -> Option<hal::OpenDevice<Vulkan>> {
  let asked = extensions(adapter)?;
  let mut conversion = vk::PhysicalDeviceSamplerYcbcrConversionFeatures::default().sampler_ycbcr_conversion(true);
  let chained = &mut conversion;
  let more: Box<hal::vulkan::CreateDeviceCallback<'_>> = Box::new(move |made| {
    for name in asked {
      if !made.extensions.contains(&name) {
        made.extensions.push(name);
      }
    }
    // wgpu-hal 31.0.1 fills this structure for the format NV12 and never chains it to what it makes the device of,
    // so the feature is chained here. A wgpu-hal that chains it too would have the structure twice in one chain,
    // which Vulkan forbids: look at `PhysicalDeviceFeatures::add_to_device_create` when the version, which is
    // pinned, changes, and set the field of `made.device_features` instead then.
    *made.create_info = std::mem::take(made.create_info).push_next(chained);
  });
  // SAFETY: only extensions the card lists are added, and a feature it says it has; nothing is taken away.
  unsafe {
    adapter.open_with_callback(
      desc.required_features,
      &desc.required_limits,
      &desc.memory_hints,
      Some(more),
    )
  }
  .inspect_err(|error| eprintln!("lurq: no device that takes hardware buffers: {error}"))
  .ok()
}

/// The extensions a device needs for the buffers, where `adapter` has all it takes: that for the buffers, and the
/// queue family their other users are of. A driver without the latter is asked for the first alone, and the
/// buffers are taken over from `VK_QUEUE_FAMILY_EXTERNAL`.
fn extensions(adapter: &hal::vulkan::Adapter) -> Option<Vec<&'static CStr>> {
  let card = adapter.physical_device_capabilities();
  let instance = adapter.shared_instance();
  // The conversion, dedicated memory and memory from outside are of Vulkan 1.1 itself.
  let version = instance.instance_api_version().min(card.properties().api_version);
  if version < vk::API_VERSION_1_1 || !card.supports_extension(hardware_buffer::NAME) {
    return None;
  }
  let mut conversion = vk::PhysicalDeviceSamplerYcbcrConversionFeatures::default();
  let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut conversion);
  // SAFETY: the instance and the card are of 1.1 or later, whose function this is.
  unsafe {
    instance
      .raw_instance()
      .get_physical_device_features2(adapter.raw_physical_device(), &mut features);
  }
  if conversion.sampler_ycbcr_conversion == vk::FALSE {
    return None;
  }
  let foreign = card.supports_extension(queue_family_foreign::NAME);
  Some(
    [hardware_buffer::NAME]
      .into_iter()
      .chain(foreign.then_some(queue_family_foreign::NAME))
      .collect(),
  )
}
