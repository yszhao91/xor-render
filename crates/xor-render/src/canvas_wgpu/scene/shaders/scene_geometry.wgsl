
@group(1) @binding(1)
var base_color_texture: texture_2d<f32>;
@group(1) @binding(2)
var normal_texture: texture_2d<f32>;
@group(1) @binding(3)
var metallic_roughness_texture: texture_2d<f32>;
@group(1) @binding(4)
var occlusion_texture: texture_2d<f32>;
@group(1) @binding(5)
var emissive_texture: texture_2d<f32>;
@group(1) @binding(6)
var material_sampler: sampler;
@group(1) @binding(8)
var normal_sampler: sampler;
@group(1) @binding(9)
var metallic_roughness_sampler: sampler;
@group(1) @binding(10)
var occlusion_sampler: sampler;
@group(1) @binding(11)
var emissive_sampler: sampler;


@vertex
fn vs_shadow(input: SceneInput) -> @builtin(position) vec4<f32> {
    return shadow_vertex(input, input.instance_slot);
}

fn shadow_vertex(input: SceneInput, instance_slot: u32) -> vec4<f32> {
    let instance = load_instance(input, instance_slot);
    // 相机层与投射层分别求交；不复用照明mask，主视锥外合格物件仍可投影。
    if instance.valid == 0u || !shadow_visible(instance.layers, instance.lighting_layers,
        instance.shadow_flags, scene.light_counts.z, scene.directional_radiance.mask) {
        return vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    return shadow_position(model_matrix(instance), input.position);
}

struct SceneOutput {
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tangent: vec4<f32>,
    @location(5) @interpolate(flat) material_slot: u32,
    // 独立插值B；Fragment不可从插值N/T重建或分别归一化三个方向。
    @location(6) bitangent: vec3<f32>,
    // 保留原8个跨阶段location：x已知交互位，y完整32位光照所属层。
    @location(7) @interpolate(flat) interaction_lighting: vec2<u32>,
}

@vertex
fn vs_scene(input: SceneInput) -> SceneOutput {
    return scene_vertex(input, input.instance_slot);
}

fn scene_vertex(input: SceneInput, instance_slot: u32) -> SceneOutput {
    var output: SceneOutput;
    let instance = load_instance(input, instance_slot);
    if instance.valid == 0u || !main_visible(instance.layers, instance.shadow_flags, scene.light_counts.z) {
        return SceneOutput(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec3<f32>(0.0),
            vec3<f32>(0.0, 1.0, 0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(1.0, 0.0, 0.0, 1.0), 0u, vec3<f32>(0.0, 0.0, -1.0), vec2<u32>(0u));
    }
    let model = model_matrix(instance);
    let position = scene_position(model, input.position, scene.view_projection);
    let world = position.world;
    let normal_transform = mat3x3<f32>(
        instance.normal_0.xyz,
        instance.normal_1.xyz,
        instance.normal_2.xyz,
    );
    let tangent_transform = mat3x3<f32>(
        instance.model_0.xyz,
        instance.model_1.xyz,
        instance.model_2.xyz,
    );
    output.position = position.clip;
    output.world_position = world.xyz;
    output.normal = normalize(normal_transform * input.normal);
    output.uv = input.uv;
    // 先完成真实身份/完整layer资格，再按当前view决定编辑交互；不回写共享Meta。
    // bit3仅关闭网格高亮，不抹除CPU选区或Gizmo几何的bit2。
    let disable_interactions = (scene.light_counts.w & 9u) != 0u;
    let interaction_flags = u32(instance.normal_1.w);
    var tint = instance.tint;
    if !disable_interactions && (interaction_flags & 2u) != 0u {
        tint *= vec4<f32>(0.35, 1.25, 2.0, 1.0);
    }
    output.color = input.color * tint;
    output.material_slot = instance.material_slot;
    output.interaction_lighting = vec2<u32>(
        select(interaction_flags, interaction_flags & 4u, disable_interactions), instance.lighting_layers);
    output.tangent = vec4<f32>(
        normalize(tangent_transform * input.tangent.xyz),
        input.tangent.w,
    );
    output.bitangent = normalize(cross(output.normal, output.tangent.xyz))
        * input.tangent.w * instance.normal_0.w;
    return output;
}

struct OwnerEdgeVertexOutput {
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) material_slot: u32,
    @location(1) @interpolate(flat) interaction_lighting: vec2<u32>,
    @location(2) @interpolate(flat) clip_plane: vec4<f32>,
}

// Owner专用顶点入口只为CAD边线计算平面裁剪方程，不扩大普通场景的插值ABI。
fn owner_edge_vertex(input: SceneInput, instance_slot: u32) -> OwnerEdgeVertexOutput {
    let surface = scene_vertex(input, instance_slot);
    let normal = normalize(surface.normal);
    let world_plane = vec4<f32>(normal, -dot(normal, surface.world_position));
    let clip_plane = transpose(scene.ray_reconstruction_matrix) * world_plane;
    return OwnerEdgeVertexOutput(
        surface.position,
        surface.material_slot,
        surface.interaction_lighting,
        clip_plane,
    );
}

@vertex
fn vs_edge_owner(input: SceneInput) -> OwnerEdgeVertexOutput {
    return owner_edge_vertex(input, input.instance_slot);
}

@vertex
fn vs_highlight_edge_owner(input: SceneInput) -> OwnerEdgeVertexOutput {
    var output = owner_edge_vertex(input, input.instance_slot);
    if (scene.light_counts.w & 1u) == 0u {
        output.interaction_lighting.x = u32(load_instance(input, input.instance_slot).normal_1.w);
    }
    return output;
}

fn is_selected_edge(input: SceneOutput) -> bool {
    return (input.interaction_lighting.x & 2u) != 0u;
}

fn is_hovered_edge(input: SceneOutput) -> bool {
    return (input.interaction_lighting.x & 1u) != 0u;
}

// 原位置/层裁剪相同；显式反馈不继承普通网格高亮显示开关。
@vertex
fn vs_highlight(input: SceneInput) -> SceneOutput {
    var output = scene_vertex(input, input.instance_slot);
    if (scene.light_counts.w & 1u) == 0u {
        output.interaction_lighting.x = u32(load_instance(input, input.instance_slot).normal_1.w);
    }
    return output;
}

@fragment
fn fs_feedback_face(input: SceneOutput) -> @location(0) vec4<f32> {
    if !material_slot_valid(input.material_slot) { discard; }
    if !is_selected_edge(input) && !is_hovered_edge(input) { discard; }
    let color = select(vec3<f32>(0.12, 0.82, 1.0), vec3<f32>(0.12, 0.40, 1.0), is_selected_edge(input));
    return vec4<f32>(encode_hdr(debug_tool_color(color)), select(0.14, 0.24, is_selected_edge(input)));
}

@fragment
fn fs_edge(input: SceneOutput) -> @location(0) vec4<f32> {
    if !material_slot_valid(input.material_slot) { discard; }
    return edge_color(input);
}

fn edge_color(input: SceneOutput) -> vec4<f32> {
    return edge_color_flags(input.interaction_lighting.x);
}

fn edge_color_flags(flags: u32) -> vec4<f32> {
    if (flags & 2u) != 0u {
        return vec4<f32>(encode_hdr(debug_tool_color(vec3<f32>(1.0, 0.45, 0.08))), 1.0);
    }
    if (flags & 1u) != 0u {
        return vec4<f32>(encode_hdr(debug_tool_color(vec3<f32>(0.12, 0.82, 1.0))), 1.0);
    }
    return vec4<f32>(encode_hdr(debug_tool_color(vec3<f32>(0.018, 0.025, 0.035))), 1.0);
}

struct OwnerEdgeFragmentOutput {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// 仅经索引邻接和恒定法线证明归属的平面边线使用此深度；场景Reverse-Z比较保持不变。
fn owner_surface_depth(input: OwnerEdgeVertexOutput) -> f32 {
    let viewport_size = scene.viewport_rect.zw;
    if any(viewport_size <= vec2<f32>(0.0)) {
        return input.position.z;
    }
    let local_pixel = input.position.xy - scene.viewport_rect.xy;
    let ndc = vec2<f32>(
        local_pixel.x * (2.0 / viewport_size.x) - 1.0,
        1.0 - local_pixel.y * (2.0 / viewport_size.y),
    );
    let plane = input.clip_plane;
    if abs(plane.z) < 1e-8 {
        return input.position.z;
    }
    // 裁剪空间平面方程在屏幕上直接给出z/w，避免反投影再投影的双重舍入。
    let depth = -(plane.x * ndc.x + plane.y * ndc.y + plane.w) / plane.z;
    // 2^-15相对Reverse-Z余量覆盖点/三角裁剪的f32舍入差；随深度缩放，不用固定世界bias。
    let bounded_depth = clamp(depth, 0.0, 1.0);
    return min(bounded_depth * (1.0 + 3.0517578125e-5), 1.0);
}

@fragment
fn fs_edge_owner(input: OwnerEdgeVertexOutput) -> OwnerEdgeFragmentOutput {
    if !material_slot_valid(input.material_slot) { discard; }
    return OwnerEdgeFragmentOutput(
        edge_color_flags(input.interaction_lighting.x),
        owner_surface_depth(input),
    );
}

@fragment
fn fs_highlight_edge(input: SceneOutput) -> @location(0) vec4<f32> {
    if !material_slot_valid(input.material_slot) { discard; }
    if is_selected_edge(input) {
        return vec4<f32>(encode_hdr(debug_tool_color(vec3<f32>(1.0, 0.45, 0.08))), 1.0);
    }
    if is_hovered_edge(input) {
        return vec4<f32>(encode_hdr(debug_tool_color(vec3<f32>(0.12, 0.82, 1.0))), 1.0);
    }
    discard;
    // DX12 FXC 要求返回值路径完整；discard 后该值不会写入附件。
    return vec4<f32>(0.0);
}

@fragment
fn fs_highlight_edge_owner(input: OwnerEdgeVertexOutput) -> OwnerEdgeFragmentOutput {
    if !material_slot_valid(input.material_slot) { discard; }
    if (input.interaction_lighting.x & 2u) != 0u {
        return OwnerEdgeFragmentOutput(
            vec4<f32>(encode_hdr(debug_tool_color(vec3<f32>(1.0, 0.45, 0.08))), 1.0),
            owner_surface_depth(input),
        );
    }
    if (input.interaction_lighting.x & 1u) != 0u {
        return OwnerEdgeFragmentOutput(
            vec4<f32>(encode_hdr(debug_tool_color(vec3<f32>(0.12, 0.82, 1.0))), 1.0),
            owner_surface_depth(input),
        );
    }
    discard;
    return OwnerEdgeFragmentOutput(vec4<f32>(0.0), 0.0);
}

// 真实作者线纯色常显；线的深度/对象身份独立于交互高亮开关。
@fragment
fn fs_authored_line(input: SceneOutput) -> @location(0) vec4<f32> {
    if !material_slot_valid(input.material_slot) { discard; }
    // CAD轮廓与独立作者线共用同一可读色政策；Game/Scene3D仍保真实材质颜色。
    if (scene.light_counts.w & 4u) != 0u || is_selected_edge(input) || is_hovered_edge(input) {
        return edge_color(input);
    }
    let material = load_material(input);
    return vec4<f32>(encode_hdr(debug_tool_color(input.color.rgb * material.base_color.rgb)), 1.0);
}
