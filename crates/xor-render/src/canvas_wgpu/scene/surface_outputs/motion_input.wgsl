// 同源144B行与128B逐view参数；只读取Prelude准备的真正已提交输入。
struct PreviousMotionSource {
    model: mat4x4<f32>,
    identity: vec4<u32>,
    lod_levels: array<u32, 16>,
}
struct MotionViewUniform {
    previous_view_projection: mat4x4<f32>,
    current_uv_transform: vec4<f32>,
    previous_uv_transform: vec4<f32>,
    flags: vec4<u32>,
    reserved: vec4<u32>,
}
@group(2) @binding(10) var<storage, read> previous_motion_sources: array<PreviousMotionSource>;
@group(2) @binding(11) var<uniform> motion_view: MotionViewUniform;
@group(2) @binding(12) var<storage, read> motion_lod_selected: array<u32>;
struct MotionVertexData { previous_clip: vec4<f32>, valid: u32 }

fn source_motion(input: SceneInput, draw: u32) -> MotionVertexData {
    var result = MotionVertexData(vec4<f32>(0.0), 0u);
    if motion_view.flags.x != 1u || draw >= motion_view.reserved.z
        || draw >= arrayLength(&previous_motion_sources) || motion_view.flags.y >= 16u {
        return result;
    }
    let previous = previous_motion_sources[draw];
    if !motion_identity_matches(draw, previous.identity) { return result; }
    if motion_view.flags.w == 1u {
        let count = motion_view.reserved.x;
        let length = arrayLength(&motion_lod_selected);
        if count == 0u || draw >= count || motion_view.flags.z >= length / count { return result; }
        let current_level = motion_lod_selected[motion_view.flags.z * count + draw] & 0x7fffffffu;
        if current_level != previous.lod_levels[motion_view.flags.y] { return result; }
    }
    // 上一姿态作用当前同版局部顶点；几何/LOD修订由history整体失效，不猜顶点对应。
    let previous_position = scene_position(previous.model, input.position, motion_view.previous_view_projection);
    result.previous_clip = previous_position.clip;
    result.valid = 1u;
    return result;
}
fn finite_motion_clip(value: vec4<f32>) -> bool {
    return all(abs(value) <= vec4<f32>(bitcast<f32>(0x7f7fffffu))) && value.w > 0.0;
}
fn motion_value(current: vec4<f32>, previous: vec4<f32>, valid: u32) -> vec4<f32> {
    // AlphaMask已通过，任何历史失效仍是真实覆盖；背景由附件Clear全0表达。
    var result = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if valid != 1u || !finite_motion_clip(current) || !finite_motion_clip(previous) { return result; }
    let current_uv = vec2<f32>(0.5 * current.x / current.w + 0.5, 0.5 - 0.5 * current.y / current.w);
    let previous_uv = vec2<f32>(0.5 * previous.x / previous.w + 0.5, 0.5 - 0.5 * previous.y / previous.w);
    let velocity = current_uv * motion_view.current_uv_transform.xy + motion_view.current_uv_transform.zw
        - previous_uv * motion_view.previous_uv_transform.xy - motion_view.previous_uv_transform.zw;
    // NaN/Inf比较为false；超过half有限域不能饱和后冒称有效速度。
    if !all(abs(velocity) <= vec2<f32>(65504.0)) { return result; }
    return vec4<f32>(velocity, 1.0, 1.0);
}
