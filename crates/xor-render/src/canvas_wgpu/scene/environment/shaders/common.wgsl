// 六个真实Cook kernel共享ABI与方向合同；没有隐式采样或未计费计数器。
struct CookParameters {
    extent_face_mip: vec4<u32>,
    counts_origin: vec4<u32>,
    source_layout: vec4<u32>,
    roughness_misc: vec4<f32>,
}
@group(0) @binding(3) var<uniform> params: CookParameters;
const PI: f32 = 3.141592653589793;

fn pixel_position(id: vec3<u32>) -> vec2<u32> {
    return id.xy + params.counts_origin.yz;
}
fn pixel_valid(pixel: vec2<u32>) -> bool {
    return all(pixel < params.extent_face_mip.xy);
}
fn cube_direction(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let p = 2.0 * uv - vec2<f32>(1.0);
    var direction = vec3<f32>(-p.x, -p.y, -1.0);
    switch face {
        case 0u: { direction = vec3<f32>(1.0, -p.y, -p.x); }
        case 1u: { direction = vec3<f32>(-1.0, -p.y, p.x); }
        case 2u: { direction = vec3<f32>(p.x, 1.0, p.y); }
        case 3u: { direction = vec3<f32>(p.x, -1.0, -p.y); }
        case 4u: { direction = vec3<f32>(p.x, -p.y, 1.0); }
        default: {}
    }
    return normalize(direction);
}
fn cube_plane(direction: vec3<f32>) -> vec2<f32> {
    let a = abs(direction);
    if a.x >= a.y && a.x >= a.z {
        if direction.x >= 0.0 { return vec2<f32>(-direction.z, -direction.y) / a.x; }
        return vec2<f32>(direction.z, -direction.y) / a.x;
    }
    if a.y >= a.z {
        if direction.y >= 0.0 { return vec2<f32>(direction.x, direction.z) / a.y; }
        return vec2<f32>(direction.x, -direction.z) / a.y;
    }
    if direction.z >= 0.0 { return vec2<f32>(direction.x, -direction.y) / a.z; }
    return vec2<f32>(-direction.x, -direction.y) / a.z;
}
// 与四个atan原函数差等价；直接det=ds*dt避免小子区的f32消减。
fn triangle_area(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, det: f32) -> f32 {
    let la = length(a);
    let lb = length(b);
    let lc = length(c);
    let denominator = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
    let ratio = det / denominator;
    // 固定正小角域用同一atan的五阶Horner式，截断相对界≤1.43e-13。
    // 此界不包含f32舍入；实际GPU仍须通过原固体角与图像门禁。
    if ratio > 0.0 && ratio <= 0.01 {
        let squared = ratio * ratio;
        return 2.0 * ratio * (1.0 + squared * (-1.0 / 3.0 + squared / 5.0));
    }
    return 2.0 * atan2(det, denominator);
}
fn rectangle_area(lo: vec2<f32>, hi: vec2<f32>) -> f32 {
    let a = vec3<f32>(lo.x, lo.y, 1.0);
    let b = vec3<f32>(hi.x, lo.y, 1.0);
    let c = vec3<f32>(hi.x, hi.y, 1.0);
    let d = vec3<f32>(lo.x, hi.y, 1.0);
    let det = (hi.x - lo.x) * (hi.y - lo.y);
    return triangle_area(a, b, c, det) + triangle_area(a, c, d, det);
}
fn texel_area(direction: vec3<f32>, size: u32) -> f32 {
    let uv = clamp((cube_plane(direction) + vec2<f32>(1.0)) * 0.5,
        vec2<f32>(0.0), vec2<f32>(1.0));
    let index = min(vec2<u32>(uv * f32(size)), vec2<u32>(size - 1u));
    let lo = 2.0 * vec2<f32>(index) / f32(size) - vec2<f32>(1.0);
    let hi = 2.0 * vec2<f32>(index + vec2<u32>(1u)) / f32(size) - vec2<f32>(1.0);
    return rectangle_area(lo, hi);
}
fn source_lod(solid_angle: f32, direction: vec3<f32>) -> f32 {
    let texel = texel_area(direction, params.source_layout.z);
    return clamp(0.5 * log2(solid_angle / texel), 0.0, f32(params.source_layout.w - 1u));
}
fn radical_inverse(value: u32) -> f32 {
    var bits = (value << 16u) | (value >> 16u);
    bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xaaaaaaaau) >> 1u);
    bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xccccccccu) >> 2u);
    bits = ((bits & 0x0f0f0f0fu) << 4u) | ((bits & 0xf0f0f0f0u) >> 4u);
    bits = ((bits & 0x00ff00ffu) << 8u) | ((bits & 0xff00ff00u) >> 8u);
    return f32(bits) * 2.3283064365386963e-10;
}
fn hammersley(index: u32, count: u32) -> vec2<f32> {
    return vec2<f32>(f32(index) / f32(count), radical_inverse(index));
}
fn tangent_basis(normal: vec3<f32>) -> mat3x3<f32> {
    var up = vec3<f32>(0.0, 0.0, 1.0);
    if abs(normal.y) < 0.99999 { up = vec3<f32>(0.0, 1.0, 0.0); }
    let tangent = normalize(cross(up, normal));
    return mat3x3<f32>(tangent, cross(normal, tangent), normal);
}
fn importance_ggx(xi: vec2<f32>, roughness: f32) -> vec3<f32> {
    let alpha = roughness * roughness;
    let cos_theta = sqrt((1.0 - xi.y) / (1.0 + (alpha * alpha - 1.0) * xi.y));
    let sin_theta = sqrt(max(0.0, 1.0 - cos_theta * cos_theta));
    let phi = 2.0 * PI * xi.x;
    return vec3<f32>(sin_theta * cos(phi), sin_theta * sin(phi), cos_theta);
}
fn distribution_ggx(normal: vec3<f32>, half_vector: vec3<f32>, roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    let no_h = dot(normal, half_vector);
    let perpendicular = cross(normal, half_vector);
    let projected = alpha * clamp(no_h, 0.0, 1.0);
    let ratio = alpha / (dot(perpendicular, perpendicular) + projected * projected);
    return ratio * ratio / PI;
}
fn visibility_times_cosine(no_v: f32, no_l: f32, roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    let a2 = alpha * alpha;
    let v = sqrt(no_v * no_v * (1.0 - a2) + a2);
    let l = sqrt(no_l * no_l * (1.0 - a2) + a2);
    if no_v >= no_l {
        let ratio = no_l / no_v;
        return 0.5 * ratio / (ratio * v + l);
    }
    let ratio = no_v / no_l;
    return 0.5 / (v + ratio * l);
}
