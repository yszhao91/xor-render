// 只用显式textureLoad；拒绝分支不依赖quad导数，任何tap禁止跨logical view。
fn history_position(uv: vec2<f32>) -> vec2<f32> {
    let p = taa.previous_rect.xy + uv * taa.previous_rect.zw - vec2<f32>(0.5);
    // UV 往返在非二次幂尺寸下有舍入误差。校验与取色共用同一足迹，避免虚假的跨轮廓采样。
    let nearest = round(p);
    let aligned = select(p, nearest, abs(p - nearest) < vec2<f32>(1.0/1024.0));
    return clamp(aligned, taa.previous_rect.xy, taa.previous_rect.xy + taa.previous_rect.zw - vec2<f32>(1.0));
}
// 颜色双线性足迹与资格检查共用同一clamp；nearest合格不代表其余颜色tap同源。
// 零权重tap不参与；sky只接受背景ID0，几何逐tap沿原预测深度阈值检查。
// 任一真实旧Blend/工具覆盖均拒绝；当前遮罩为零也不能证明旧HDR干净。
fn history_taps_valid(uv: vec2<f32>, token: u32, predicted_distance: f32) -> bool {
    let position = history_position(uv);
    let base = vec2<i32>(floor(position));
    let fraction = fract(position);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            let weight_x = select(1.0 - fraction.x, fraction.x, x == 1);
            let weight_y = select(1.0 - fraction.y, fraction.y, y == 1);
            if weight_x == 0.0 || weight_y == 0.0 { continue; }
            let tap = previous_pixel(base + vec2<i32>(x, y));
            if textureLoad(previous_reactive, tap, 0).r > 0.0 { return false; }
            if textureLoad(previous_id, tap, 0).r != token { return false; }
            if token != 0u {
                let distance = view_depth(textureLoad(previous_depth, tap, 0).r);
                if !finite(distance)
                    || abs(distance - predicted_distance) > taa.response.z * predicted_distance {
                    return false;
                }
            }
        }
    }
    return true;
}
fn history_color(uv: vec2<f32>) -> vec3<f32> {
    let position = history_position(uv);
    let base = vec2<i32>(floor(position));
    let fraction = fract(position);
    let a = textureLoad(previous_color, previous_pixel(base), 0).rgb;
    // 稳定机位或整数位移只有一个有效采样，不读取其余三个无权重的颜色。
    if all(fraction == vec2<f32>(0.0)) { return a; }
    let b = textureLoad(previous_color, previous_pixel(base + vec2<i32>(1, 0)), 0).rgb;
    let c = textureLoad(previous_color, previous_pixel(base + vec2<i32>(0, 1)), 0).rgb;
    let d = textureLoad(previous_color, previous_pixel(base + vec2<i32>(1, 1)), 0).rgb;
    return mix(mix(a, b, fraction.x), mix(c, d, fraction.x), fraction.y);
}
// 把投影采样相位从速度中扣除。存储的历史颜色已经对齐像素中心。
// 两帧抖动单位为视口像素，速度及返回值为视口局部 UV。
fn physical_motion(raster_motion: vec2<f32>) -> vec2<f32> {
    let residual = raster_motion - (taa.jitter.xy - taa.jitter.zw) / taa.current_rect.zw;
    // 半精度速度的舍入可能让静物跨到相邻 ID。仅消去小于 1/256 像素的残差。
    return select(residual, vec2<f32>(0.0), abs(residual * taa.current_rect.zw) < vec2<f32>(1.0 / 256.0));
}

struct SurfaceProxy {
    pixel: vec2<i32>,
    id: u32,
    depth: f32,
    found: bool,
}
struct Neighborhood {
    mean: vec3<f32>,
    deviation: vec3<f32>,
    lower: vec3<f32>,
    upper: vec3<f32>,
    reactive: f32,
    proxy: SurfaceProxy,
    coverage: vec3<f32>,
    rejected: vec3<f32>,
    edge: bool,
}

// 相位 j 在 [-0.5, 0.5] 像素内。线性帐篷核和二次 B 样条都保常量与一阶矩。
// 越靠近像素中心越能减少跨物体扩散，半像素时两者重合，不引入负瓣。
fn coverage_kernel(j: f32, width: f32) -> vec3<f32> {
    let tent = vec3<f32>(max(-j, 0.0), 1.0 - abs(j), max(j, 0.0));
    let spread = width * (0.5 - abs(j)) * (0.5 - abs(j));
    return tent + vec3<f32>(spread, -2.0*spread, spread);
}

fn neighborhood(pixel: vec2<i32>) -> Neighborhood {
    var mean = vec3<f32>(0.0);
    var square = vec3<f32>(0.0);
    var lower = vec3<f32>(65504.0);
    var upper = vec3<f32>(-65504.0);
    var reactive = 0.0;
    var coverage = vec3<f32>(0.0);
    var proxy = SurfaceProxy(pixel, 0u, 0.0, false);
    // 验证通过时保留更细的轮廓。没有可信历史的亚像素表面需要更宽的本帧足迹。
    // 两个核共用九次读色，宽核仍保持相位的一阶矩，不对背景做额外采样。
    let kx = coverage_kernel(taa.jitter.x, 0.25);
    let ky = coverage_kernel(taa.jitter.y, 0.25);
    let rx = coverage_kernel(taa.jitter.x, 0.56);
    let ry = coverage_kernel(taa.jitter.y, 0.56);
    var rejected = vec3<f32>(0.0);
    let center = textureLoad(current_id, pixel, 0).r;
    var edge = false;
    var farthest = 1.0;
    // 同一遍取颜色、覆盖和反向深度。表面解析保证有效几何 ID 非零，只取胜出者的速度。
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let tap = current_pixel(pixel + vec2<i32>(x, y));
            let raw = textureLoad(current_color, tap, 0).rgb;
            let color = ycocg(raw);
            mean += color;
            square += color * color;
            lower = min(lower, color);
            upper = max(upper, color);
            reactive = max(reactive, textureLoad(reactive_mask, tap, 0).r);
            let token = textureLoad(current_id, tap, 0).r;
            let depth = textureLoad(current_depth, tap, 0).r;
            edge = edge || token != center;
            farthest = min(farthest, depth);
            coverage += raw * (kx[x+1] * ky[y+1]);
            rejected += raw * (rx[x+1] * ry[y+1]);
            if token != 0u && (!proxy.found || depth > proxy.depth) {
                proxy = SurfaceProxy(tap, token, depth, true);
            }
        }
    }
    // 一株植物的前后枝条可能共用同一 ID。只处理有可见对比度的轮廓，平坦内部保留原始细节。
    let layered = taa.previous_depth_params.z < 0.5 && farthest < 0.97 * proxy.depth;
    let contrast = upper.x - lower.x > 0.09 * max(upper.x, 1e-5);
    mean /= 9.0;
    let deviation = sqrt(max(square / 9.0 - mean * mean, vec3<f32>(0.0)));
    return Neighborhood(mean, deviation, lower, upper, reactive, proxy, coverage, rejected, (edge || layered) && contrast);
}
