// 固定32点世界空间遮蔽与5×5深度/法线保边滤波，不持有时域历史。
struct AoParams {
    inverse_view_projection: mat4x4<f32>,
    view_projection: mat4x4<f32>,
    rect: vec4<u32>,
    settings: vec4<f32>,
};
@group(0) @binding(0) var surface_depth: texture_2d<f32>;
@group(0) @binding(1) var surface_normal: texture_2d<f32>;
@group(0) @binding(2) var raw_ao: texture_2d<f32>;
@group(0) @binding(3) var<uniform> ao: AoParams;
struct AoVertex { @builtin(position) position: vec4<f32> };
@vertex fn vs_ao(@builtin(vertex_index) index: u32) -> AoVertex {
    let p = array<vec2<f32>, 3>(vec2(-1.0,-1.0), vec2(3.0,-1.0), vec2(-1.0,3.0));
    var result: AoVertex;
    result.position = vec4(p[index],0.0,1.0);
    return result;
}
fn inside(pixel: vec2<i32>) -> bool {
    return all(pixel >= vec2<i32>(ao.rect.xy)) && all(pixel < vec2<i32>(ao.rect.xy + ao.rect.zw));
}
fn world(pixel: vec2<f32>, depth: f32) -> vec3<f32> {
    let uv = (pixel - vec2<f32>(ao.rect.xy)) / vec2<f32>(ao.rect.zw);
    let h = ao.inverse_view_projection * vec4(uv.x*2.0-1.0,1.0-uv.y*2.0,depth,1.0);
    return h.xyz / h.w;
}
fn normal_at(pixel: vec2<i32>) -> vec3<f32> {
    return textureLoad(surface_normal,pixel,0).xyz;
}
// 非零signed法线是覆盖证据；Reverse远面depth0与背景0不能只靠深度区分。
fn covered(n: vec3<f32>) -> bool { return dot(n,n) > 0.25; }
@fragment fn fs_ao(input: AoVertex) -> @location(0) f32 {
    let pixel = vec2<i32>(input.position.xy);
    let n0 = normal_at(pixel);
    if !covered(n0) { return 1.0; }
    let n = normalize(n0);
    let depth = textureLoad(surface_depth,pixel,0).x;
    let p = world(input.position.xy,depth);
    let radius = ao.settings.x;
    let dx = distance(p,world(input.position.xy+vec2(1.0,0.0),depth));
    let dy = distance(p,world(input.position.xy+vec2(0.0,1.0),depth));
    // 有限32点不能覆盖无限大footprint；128px限制属于首层空间近似质量边界。
    let disk = clamp(vec2(radius)/max(vec2(dx,dy),vec2(1e-12)),vec2(1.0),vec2(128.0));
    var obscurance = 0.0;
    for (var i = 0u; i < 32u; i += 1u) {
        let angle = f32(i) * 2.39996323;
        let r = sqrt((f32(i)+0.5)/32.0);
        let qpixel = pixel + vec2<i32>(round(vec2(cos(angle),sin(angle))*disk*r));
        if !inside(qpixel) || !covered(normal_at(qpixel)) { continue; }
        let q = world(vec2<f32>(qpixel)+vec2(0.5),textureLoad(surface_depth,qpixel,0).x);
        let v = q-p;
        let d = length(v);
        if d <= 1e-10 || d >= radius { continue; }
        let horizon = max(0.0,(dot(n,v)-ao.settings.z)/d);
        let falloff = max(0.0,1.0-(d/radius)*(d/radius));
        obscurance += horizon * falloff;
    }
    return clamp(1.0-ao.settings.y*obscurance/32.0,0.0,1.0);
}
@fragment fn fs_ao_filter(input: AoVertex) -> @location(0) f32 {
    let pixel = vec2<i32>(input.position.xy);
    let n0 = normal_at(pixel);
    if !covered(n0) { return 1.0; }
    let n = normalize(n0);
    let p = world(input.position.xy,textureLoad(surface_depth,pixel,0).x);
    var sum = 0.0;
    var weight = 0.0;
    for (var y = -2; y <= 2; y += 1) {
        for (var x = -2; x <= 2; x += 1) {
            let qpixel = pixel+vec2(x,y);
            if !inside(qpixel) { continue; }
            let qn = normal_at(qpixel);
            if !covered(qn) { continue; }
            let q = world(vec2<f32>(qpixel)+vec2(0.5),textureLoad(surface_depth,qpixel,0).x);
            let planar = abs(dot(n,q-p))/max(ao.settings.x*0.1,1e-10);
            let depth_weight = exp(-planar*planar);
            let normal_weight = pow(max(0.0,dot(n,normalize(qn))),16.0);
            let spatial = exp(-f32(x*x+y*y)*0.25);
            let w = depth_weight*normal_weight*spatial;
            sum += textureLoad(raw_ao,qpixel,0).x*w;
            weight += w;
        }
    }
    return sum/max(weight,1e-10);
}
