#version 450
// See `hardware_buffer.vert`, which says how the `.spv` file is made of this.
layout(push_constant) uniform Part {
  vec2 offset;
  vec2 scale;
  vec2 least;
  vec2 most;
} part;

// Its sampler is one of the pipeline's layout, with the conversion in it: what is read is red, green and blue.
layout(set = 0, binding = 0) uniform sampler2D picture;

layout(location = 0) in vec2 place;
layout(location = 0) out vec4 color;

void main() {
  color = vec4(texture(picture, clamp(place, part.least, part.most)).rgb, 1.0);
}
