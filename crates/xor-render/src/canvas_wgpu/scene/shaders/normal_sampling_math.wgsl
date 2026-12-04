// 有界像素足迹的数值门；合法超域不拒绝作者材质，只回到几何过滤。
fn normal_sampling_finite2(value: vec2<f32>) -> bool {
    return all(abs(value) <= vec2<f32>(3.402823466e+38));
}

fn normal_sampling_finite3(value: vec3<f32>) -> bool {
    return all(abs(value) <= vec3<f32>(3.402823466e+38));
}

fn normal_sampling_domain(dx: vec2<f32>, dy: vec2<f32>, extent: vec2<f32>,
    frame: mat3x3<f32>, current: vec3<f32>) -> bool {
    if !normal_sampling_finite2(dx) || !normal_sampling_finite2(dy)
        || !normal_sampling_finite3(current) || !normal_sampling_finite3(frame[0])
        || !normal_sampling_finite3(frame[1]) || !normal_sampling_finite3(frame[2]) {
        return false;
    }
    // UV位置与LOD驻留梯度不是一回事；这里度量实际level0上的整个像素平行四边形。
    let span = (abs(dx) + abs(dy)) * extent;
    if !normal_sampling_finite2(span) || any(span > vec2<f32>(4.0)) { return false; }
    let largest = max(max(max(abs(frame[0].x), abs(frame[0].y)), abs(frame[0].z)),
        max(max(max(abs(frame[1].x), abs(frame[1].y)), abs(frame[1].z)),
            max(max(abs(frame[2].x), abs(frame[2].y)), abs(frame[2].z))));
    if largest == 0.0 { return false; }
    // 联合正尺度保方向/镜像，奇异插值框架不假装可分辨纹理带宽。
    return dot(cross(frame[0] / largest, frame[1] / largest), frame[2] / largest) != 0.0;
}

fn normal_sampling_texture_variance(mean_squared_distance: f32, threshold: f32) -> f32 {
    // 每个tap已是实际最终单位法线，不再套Jacobian或原texel分布缩放。
    return 0.5 * min(mean_squared_distance, threshold * threshold);
}
