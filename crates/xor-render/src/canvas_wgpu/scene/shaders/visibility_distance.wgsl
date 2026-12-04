// Flat/HISM/LOD共享世界AABB最近距离；这是显式政策，不是HLOD、渐隐或遮挡算法。
fn visibility_bound_valid(bound: Bounds) -> bool {
    let largest = 3.402823466e38;
    return bound.center.w == 1.0
        && all(abs(bound.center.xyz) <= vec3<f32>(largest))
        && all(bound.extent.xyz >= vec3<f32>(0.0))
        && all(bound.extent.xyz <= vec3<f32>(largest));
}

fn distance_visible(bound: Bounds, eye: vec3<f32>, maximum: f32) -> bool {
    // 无效bounds保守留下，不能凭错误几何删除对象；CPU通常已以w=0发布此状态。
    if maximum <= 0.0 || !visibility_bound_valid(bound) { return true; }
    // 先归一化坐标再相减，避免大坐标相反符号相减或距离平方溢出。
    let magnitude = max(max(max(abs(eye.x), abs(eye.y)), abs(eye.z)),
        max(max(max(abs(bound.center.x), abs(bound.center.y)), abs(bound.center.z)),
            max(max(max(bound.extent.x, bound.extent.y), bound.extent.z), maximum)));
    let scale = max(magnitude, 1.0);
    let nearest = max(abs(eye / scale - bound.center.xyz / scale)
        - bound.extent.xyz / scale, vec3<f32>(0.0));
    let radius = maximum / scale;
    // 浮点误差只扩大可见范围；接触阈值和大AABB近端始终保留。
    // L1绝对端点上界随AABB包含关系单调；HISM父节点不能比子对象收紧误差保护。
    let epsilon = 0.00001 * (dot(abs(eye / scale), vec3<f32>(1.0))
        + dot(abs(bound.center.xyz / scale), vec3<f32>(1.0)) + dot(bound.extent.xyz / scale, vec3<f32>(1.0))
        + radius + 1.0 / scale);
    return length(nearest) <= radius + epsilon;
}

fn view_distance_visible(bound: Bounds) -> bool {
    return distance_visible(bound,
        bitcast<vec3<f32>>(vec3<u32>(params.levels[2].w, params.levels[3].w, params.levels[4].w)),
        bitcast<f32>(params.levels[5].w));
}
