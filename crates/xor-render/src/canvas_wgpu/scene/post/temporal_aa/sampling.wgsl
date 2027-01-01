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
fn valid_history_pixel(tap: vec2<i32>, token: u32, predicted_distance: f32) -> bool {
    if textureLoad(previous_reactive, tap, 0).r > 0.0 ||
        textureLoad(previous_id, tap, 0).r != token { return false; }
    return history_depth_matches(tap, token, predicted_distance);
}
fn history_depth_matches(tap: vec2<i32>, token: u32, predicted_distance: f32) -> bool {
    if token == 0u { return true; }
    let distance = view_depth(textureLoad(previous_depth, tap, 0).r);
    return finite(distance) && abs(distance - predicted_distance) <= taa.response.z * predicted_distance;
}

fn history_taps_valid(position: vec2<f32>, token: u32, predicted_distance: f32) -> bool {
    let base = vec2<i32>(floor(position));
    let fraction = fract(position);
    // 与 history_color 使用同一双线性足迹，按行验证每个非零权重。避免动态循环和重复取整。
    if !valid_history_pixel(previous_pixel(base), token, predicted_distance) { return false; }
    if fraction.x != 0.0 &&
        !valid_history_pixel(previous_pixel(base + vec2<i32>(1, 0)), token, predicted_distance) { return false; }
    if fraction.y != 0.0 {
        if !valid_history_pixel(previous_pixel(base + vec2<i32>(0, 1)), token, predicted_distance) { return false; }
        if fraction.x != 0.0 &&
            !valid_history_pixel(previous_pixel(base + vec2<i32>(1, 1)), token, predicted_distance) { return false; }
    }
    return true;
}
// 等尺寸视图重验通过后只取已验证的这个历史像素，避免 UV 往返混入相邻身份。
fn coverage_tap(pixel: vec2<i32>) -> vec2<i32> {
    return previous_pixel(pixel - vec2<i32>(taa.current_rect.xy) + vec2<i32>(taa.previous_rect.xy));
}
// 细叶的一像素足迹可能交替命中数个表面。只有上次的获胜面仍在当前足迹内，
// 且自身运动与预测深度独立成立，才允许复用原像素已积分的覆盖色。禁止从旁边借颜色。
fn coverage_history(pixel: vec2<i32>, uv: vec2<f32>, layered: bool) -> bool {
    if any(taa.previous_rect.zw != taa.current_rect.zw) { return false; }
    let tap = coverage_tap(pixel);
    if textureLoad(previous_reactive,tap,0).r > 0.0 { return false; }
    let id = textureLoad(previous_id,tap,0).r;
    // 单层细枝一度完全落在像素之间时，背景无遮挡；下一帧不能用它冲淡新出现的细枝。
    // 只有三种以上身份交叠的足迹才重验非中心层。普通轮廓保持中心同源的规则。
    if !layered && id != textureLoad(current_id,pixel,0).r { return false; }
    // 九个候选共享同一份历史深度，预测深度和速度仍分别验证。天空不读取深度。
    var prior = 0.0;
    if id == 0u {
        let sky = sky_previous_uv(uv);
        if sky.z == 0.0 || length(physical_motion(uv-sky.xy)*taa.current_rect.zw) > 0.125 { return false; }
    } else {
        prior = view_depth(textureLoad(previous_depth, tap, 0).r);
        if !finite(prior) { return false; }
    }
    for (var i=0; i<9; i++) {
        // 先查中心，其余八点按行走。运动和预测深度只为命中的身份读取。
        let k = (i + 4) % 9;
        let p = current_pixel(pixel + vec2<i32>(k%3-1,k/3-1));
        if textureLoad(current_id,p,0).r != id { continue; }
        if id == 0u { return true; }
        let motion = textureLoad(current_motion,p,0);
        if motion.w < 0.5 || motion.z < 0.5 || !finite2(motion.xy)
            || length(physical_motion(motion.xy)*taa.current_rect.zw) > 0.125 { continue; }
        let d = view_depth(textureLoad(predicted_depth,p,0).r);
        if finite(d) && abs(prior-d) <= taa.response.z*d { return true; }
    }
    return false;
}

// 仅在同向、同速的两层亚像素轮廓上重验。前后层必须同时出现在历史足迹里。
// 任何异物、真实显露、天空、透明覆盖或深度不一致都拒绝。禁止只把前景权重归一化。
fn paired_coverage(position:vec2<f32>, front:u32, distance:f32, back:vec2<i32>, velocity:vec2<f32>)->bool {
    let other=textureLoad(current_id,back,0).r;
    if other==0u || other==front { return false; }
    let motion=textureLoad(current_motion,back,0);
    if motion.w<0.5 || motion.z<0.5 || !finite2(motion.xy) { return false; }
    // 两个投影运动的差须在 1/32 像素内。独立风动或明显视差不共用混合覆盖。
    if length((physical_motion(motion.xy)-velocity)*taa.current_rect.zw)>0.03125 { return false; }
    let d=view_depth(textureLoad(predicted_depth,back,0).r);
    if !finite(d) { return false; }
    let base=vec2<i32>(floor(position));
    let f=fract(position);
    var mask=0u;
    for(var i=0;i<4;i++){
        let offset=vec2<i32>(i%2,i/2);
        if (offset.x==1 && f.x==0.0) || (offset.y==1 && f.y==0.0) { continue; }
        let tap=previous_pixel(base+offset);
        let id=textureLoad(previous_id,tap,0).r;
        let near=id==front;
        if (!near && id!=other) || textureLoad(previous_reactive,tap,0).r>0.0 { return false; }
        if !history_depth_matches(tap,id,select(d,distance,near)) { return false; }
        mask |= select(2u,1u,near);
    }
    return mask==3u;
}

fn history_color(position: vec2<f32>) -> vec3<f32> {
    let base = vec2<i32>(floor(position));
    let fraction = fract(position);
    let a = textureLoad(previous_color, previous_pixel(base), 0).rgb;
    // 稳定机位或整数位移只有一个有效采样，不读取其余三个无权重的颜色。
    if all(fraction == vec2<f32>(0.0)) { return a; }
    // 纯水平或垂直运动时，正交方向的样本未通过身份验证且权重恒为零，绝不读取。
    if fraction.x == 0.0 {
        return mix(a,textureLoad(previous_color,previous_pixel(base+vec2<i32>(0,1)),0).rgb,fraction.y);
    }
    let b = textureLoad(previous_color, previous_pixel(base + vec2<i32>(1, 0)), 0).rgb;
    if fraction.y == 0.0 {return mix(a,b,fraction.x);}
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
    multi_surface: bool,
    far_pixel: vec2<i32>,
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
    var other = center;
    var multi_surface = false;
    var farthest = 1.0;
    var far_pixel = pixel;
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
            multi_surface = multi_surface || (token != center && other != center && token != other);
            other = select(other,token,token != center);
            if depth < farthest { far_pixel = tap; farthest = depth; }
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
    return Neighborhood(mean, deviation, lower, upper, reactive, proxy, coverage, rejected, (other != center || layered) && contrast, multi_surface, far_pixel);
}
