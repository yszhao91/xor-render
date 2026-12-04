// 真实两级model/VP的全层局部AABB包围。未知/近面/eye/有限域失败始终base。
struct LodMetric {
    clip: array<I32, 4>, scale: I32, x_norm: I32, y_norm: I32, w_norm: I32, valid: u32
}
fn lod_metric(model: mat4x4<f32>, vp: mat4x4<f32>, lower: vec3<f32>, upper: vec3<f32>) -> LodMetric {
    var result: LodMetric;
    result.valid = 0u;
    if model[0].w != 0.0 || model[1].w != 0.0 || model[2].w != 0.0 || model[3].w != 1.0 {
        return result;
    }
    let local = array<I32, 4>(i_range(lower.x, upper.x), i_range(lower.y, upper.y),
        i_range(lower.z, upper.z), i_point(1.0));
    let world = i_transform(model, local);
    result.clip = i_transform(vp, world);
    for (var axis = 0u; axis < 4u; axis += 1u) {
        if result.clip[axis].valid == 0u { return result; }
    }
    // Reverse-Z的近面半空间是w-z>=0；区间相减也必须向外包围，触近面立即base。
    let near = i_add(result.clip[3], i_range(-result.clip[2].hi, -result.clip[2].lo));
    // z<=0是远面，保留该侧的既有保守base；未知近面或eye域也不能选择较粗几何。
    if near.valid == 0u || near.lo <= 0.0 || result.clip[2].lo <= 0.0
        || result.clip[3].lo <= LOD_NORMAL_MIN { return result; }
    result.scale = i_model_scale(model);
    result.x_norm = i_row_norm(vp, 0u);
    result.y_norm = i_row_norm(vp, 1u);
    result.w_norm = i_row_norm(vp, 3u);
    if result.scale.valid == 0u || result.x_norm.valid == 0u || result.y_norm.valid == 0u
        || result.w_norm.valid == 0u { return result; }
    result.valid = 1u;
    return result;
}
// 同source/view的导数与两门槛只生成一次；保留原区间算子与乘法结合顺序。
struct LodProjection {
    scale: I32, derivative: array<I32, 2>, half_extent: array<I32, 2>,
    hard_rhs: I32, enter_rhs: I32, valid: u32
}
fn lod_projection(metric: LodMetric, viewport: vec4<f32>) -> LodProjection {
    var projection: LodProjection;
    projection.scale = metric.scale;
    projection.valid = metric.valid;
    let minimum_w = i_point(metric.clip[3].lo);
    let square_w = i_mul(minimum_w, minimum_w);
    projection.hard_rhs = i_mul(i_point(viewport.z), square_w);
    projection.enter_rhs = i_mul(i_point(viewport.w), square_w);
    for (var axis = 0u; axis < 2u; axis += 1u) {
        let clip_size = i_upper(i_abs(metric.clip[axis]));
        var norm = metric.x_norm;
        if axis == 1u { norm = metric.y_norm; }
        // 投影深度项不可省略；不改为reciprocal或重新结合误差乘法。
        projection.derivative[axis] = i_add(i_mul(norm, minimum_w), i_mul(clip_size, metric.w_norm));
        projection.half_extent[axis] = i_point(viewport[axis]);
    }
    return projection;
}
fn lod_bound_fits(lhs: I32, rhs: I32) -> bool {
    return lhs.valid != 0u && rhs.valid != 0u && lhs.hi <= rhs.lo && rhs.lo > 0.0;
}
// x为原硬门，y为进入门。每层只生成一次world误差及两轴左项。
fn lod_error_gates(projection: LodProjection, error: f32) -> vec2<bool> {
    if projection.valid == 0u || !i_finite(error) || error < 0.0 { return vec2<bool>(false); }
    // 合法零误差可共面重三角化；不把underflow到0的非零乘积当零误差。
    if error == 0.0 { return vec2<bool>(true); }
    let error_world = i_mul(i_point(error), projection.scale);
    var gates = vec2<bool>(true);
    for (var axis = 0u; axis < 2u; axis += 1u) {
        let lhs = i_mul(i_mul(projection.half_extent[axis], error_world), projection.derivative[axis]);
        gates.x = gates.x && lod_bound_fits(lhs, projection.hard_rhs);
        gates.y = gates.y && lod_bound_fits(lhs, projection.enter_rhs);
    }
    return gates;
}
