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
    // XOR_GATHER_TAPS
    return clamp(1.0-ao.settings.y*obscurance/32.0,0.0,1.0);
}
@fragment fn fs_ao_filter(input: AoVertex) -> @location(0) f32 {
    let pixel = vec2<i32>(input.position.xy);
    let n0 = normal_at(pixel);
    if !covered(n0) { return 1.0; }
    let n = normalize(n0);
    let p = world(input.position.xy,textureLoad(surface_depth,pixel,0).x);
    var sum = vec2<f32>(0.0);
    // XOR_FILTER_TAPS
    return sum.x/max(sum.y,1e-10);
}

// 每个调用点的序号、角度与半径在管线编译期已知。热路径只读原深度、覆盖和投影。
fn gather_tap(pixel:vec2<i32>,p:vec3<f32>,n:vec3<f32>,disk:vec2<f32>,radius:f32,i:u32)->f32 {
    let angle = f32(i) * 2.39996323;
    let r = sqrt((f32(i)+0.5)/32.0);
    let qpixel = pixel + vec2<i32>(round(vec2(cos(angle),sin(angle))*disk*r));
    // 边界访问夹到当前视图内，原越界权重为零，背景像素不反投影到无穷远。
    let at = clamp(qpixel,vec2<i32>(ao.rect.xy),vec2<i32>(ao.rect.xy + ao.rect.zw)-1);
    let valid = all(at==qpixel) & covered(normal_at(at));
    let depth = textureLoad(surface_depth,at,0).x;
    let q = world(vec2<f32>(at)+vec2(0.5),select(1.0,depth,valid));
    let v=q-p;
    let d=length(v);
    let horizon=max(0.0,(dot(n,v)-ao.settings.z)/max(d,1e-10));
    let falloff=max(0.0,1.0-(d/radius)*(d/radius));
    return select(0.0,horizon*falloff,valid & (d>1e-10) & (d<radius));
}

// 一个邻域样本的加权值和权重共用覆盖判断。只将不可用的坐标夹回本视图。
fn filter_tap(pixel:vec2<i32>,p:vec3<f32>,n:vec3<f32>,delta:vec2<i32>)->vec2<f32>{
    let qpixel=pixel+delta;
    let at=clamp(qpixel,vec2<i32>(ao.rect.xy),vec2<i32>(ao.rect.xy + ao.rect.zw)-1);
    let qn=normal_at(at);
    let valid=all(at==qpixel) & covered(qn);
    let depth=textureLoad(surface_depth,at,0).x;
    let q=world(vec2<f32>(at)+vec2(0.5),select(1.0,depth,valid));
    let planar=abs(dot(n,q-p))/max(ao.settings.x*0.1,1e-10);
    let depth_weight=exp(-planar*planar);
    let normal_weight=pow(max(0.0,dot(n,normalize(select(n,qn,valid)))),16.0);
    let spatial=exp(-f32(delta.x*delta.x+delta.y*delta.y)*0.25);
    let w=select(0.0,depth_weight*normal_weight*spatial,valid);
    return vec2<f32>(textureLoad(raw_ao,at,0).x*w,w);
}

// 5×5 中心仍占原累加位置。同一个片元已验证覆盖，并持有相同的归一化法线。
// 中心偏移与平面距离为零，两个指数权重为 1。保留法线内积的实际 f32 舍入。
fn filter_center(pixel:vec2<i32>, n:vec3<f32>)->vec2<f32> {
    let w=pow(max(0.0,dot(n,n)),16.0);
    return vec2<f32>(textureLoad(raw_ao,pixel,0).x*w,w);
}
