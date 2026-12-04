from xsl import f32, u32, vec2, vec4, uvec2, uvec4, ivec2, builtin, location, uniform, resource, texture_2d, vertex, fragment
class ScenePostView:
    rect: uvec4
    atlas_extent: uvec2
    flags: u32
    padding: u32
    hdr_units: vec4
color: texture_2d[f32] = resource(group=0, binding=0)
depth: texture_2d[f32] = resource(group=0, binding=1)
view: ScenePostView = uniform(group=0, binding=2)
@vertex()
def vs(index: builtin[u32, "vertex_index"]) -> builtin[vec4, "position"]:
    positions = [vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0)]
    return vec4(positions[index], 0.0, 1.0)
@fragment()
def fs(position: builtin[vec4, "position"]) -> location[vec4, 0]:
    pixel = clamp(uvec2(position.xy), view.rect.xy, view.rect.xy + view.rect.zw - uvec2(1))
    old = texture_load(color, ivec2(pixel), 0)
    z = texture_load(depth, ivec2(pixel), 0).x
    factor = 2.0 if z > 0.5 else 0.5
    return vec4(old.xyz * factor, old.w)
