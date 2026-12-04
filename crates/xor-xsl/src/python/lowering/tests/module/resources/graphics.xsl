from xsl import vec2, vec3, vec4, u32, resource, sampler, texture_2d, texture_3d, vertex, fragment, builtin, location
class Varyings:
    position: builtin[vec4, "position"]
    uv: location[vec2, 0]
image: texture_2d[f32] = resource(group=0, binding=0)
linear: sampler = resource(group=0, binding=1)
volume: texture_3d[f32] = resource(group=0, binding=2)
def image_sample(image: texture_2d[f32], linear: sampler, uv: vec2) -> vec4:
    return texture_sample(image, linear, uv)
@vertex()
def vs(index: builtin[u32, "vertex_index"]) -> Varyings:
    positions = [vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0)]
    position = positions[index]
    return Varyings(vec4(position, 0.0, 1.0), position * 0.5 + 0.5)
@fragment()
def fs(value: Varyings) -> location[vec4, 0]:
    color = image_sample(image, linear, value.uv)
    other = texture_sample_level(volume, linear, vec3(value.uv, 0.5), 0.0)
    return color * 0.5 + other * 0.5
