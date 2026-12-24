#version 450
// The picture in a buffer of a decoder's on Android, over the whole of its target: one triangle, with no vertices
// given. `hardware_buffer.frag` has the other half, and `Part` of `hardware_buffers/kept.rs` is what is pushed.
//
// wgpu has no sampler that converts gray and color as it reads (`VkSamplerYcbcrConversion`), so its own shaders
// cannot read such a buffer, and these two are given to Vulkan as they are. After a change here, make the `.spv`
// files again with the NDK's compiler, in this directory:
//
//   for one in vert frag; do
//     $ANDROID_NDK_HOME/shader-tools/<system>/glslc --target-env=vulkan1.1 -O hardware_buffer.$one -o hardware_buffer.$one.spv
//   done
layout(push_constant) uniform Part {
  vec2 offset;
  vec2 scale;
  vec2 least;
  vec2 most;
} part;

layout(location = 0) out vec2 place;

void main() {
  vec2 corner = vec2((gl_VertexIndex << 1) & 2, gl_VertexIndex & 2);
  place = part.offset + corner * part.scale;
  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
