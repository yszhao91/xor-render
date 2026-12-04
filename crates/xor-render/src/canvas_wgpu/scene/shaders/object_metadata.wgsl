// Meta.identity.w内部bit2标记工具，交互bit0/1和原32B结构保持。
// 对象ABI10：x相机层、y光照层、z阴影政策；内部w=HLOD组+1/最高位proxy。公共Instance仍零。
struct ObjectMeta {
    identity: vec4<u32>,
    layer_data: vec4<u32>,
    // ABI独立追加16B，业务seed不重用保留/层/HLOD标志。
    coverage_seed: vec4<u32>,
}

// 此helper不声明绑定；调用方先核对arrayLength，再加载真实同版Meta。
fn object_meta_valid(object_info: ObjectMeta, reference: vec4<u32>) -> bool {
    return object_info.identity.y == 1u && object_info.identity.x == reference.y
        && object_info.identity.z == reference.z && (object_info.identity.w & ~7u) == 0u
        && shadow_flags_valid(object_info.layer_data.z) && hlod_role_valid(object_info.layer_data.w);
}

// 零mask合法地隐藏全部对象，最高位也保持u32精确，不借浮点或交互位。
fn layers_visible(layers: u32, cull_mask: u32) -> bool {
    return (layers & cull_mask) != 0u;
}

fn shadow_flags_valid(flags: u32) -> bool {
    // CastWhenHidden包含IgnoreCameraLayers；未知位不能洗成合法政策。
    return (flags & ~7u) == 0u && ((flags & 4u) == 0u || (flags & 2u) != 0u);
}

fn main_visible(layers: u32, flags: u32, camera_mask: u32) -> bool {
    return shadow_flags_valid(flags) && (flags & 1u) == 0u && layers_visible(layers, camera_mask);
}

fn shadow_visible(layers: u32, lighting_layers: u32, flags: u32,
                  camera_mask: u32, caster_mask: u32) -> bool {
    return shadow_flags_valid(flags) && (lighting_layers & caster_mask) != 0u
        && ((flags & 1u) == 0u || (flags & 4u) != 0u)
        && ((flags & 2u) != 0u || layers_visible(layers, camera_mask));
}

// Derived角色只由已验证森林装配；不能把任意未知位洗成合法公共输入。
fn hlod_role_valid(role: u32) -> bool {
    return role == 0u || ((role & 0x7fff0000u) == 0u && (role & 65535u) > 0u && (role & 65535u) <= 4096u);
}
fn hlod_proxy(role: u32) -> bool { return (role & 0x80000000u) != 0u; }
