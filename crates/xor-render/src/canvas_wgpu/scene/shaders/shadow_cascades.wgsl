// 正交级联的接收平面深度斜率：逆转置法线不受每级半径/深度范围影响。
// 法线来自实际三角形，不能用法线贴图伪造接收几何。退化/掠射平面保留原偏移。
fn cascade_depth_gradient(matrix: mat4x4<f32>, normal: vec3<f32>) -> vec2<f32> {
    let x = vec3<f32>(matrix[0].x, matrix[1].x, matrix[2].x);
    let y = vec3<f32>(matrix[0].y, matrix[1].y, matrix[2].y);
    let z = vec3<f32>(matrix[0].z, matrix[1].z, matrix[2].z);
    let plane = vec3<f32>(dot(normal, x) / dot(x, x),
        dot(normal, y) / dot(y, y), dot(normal, z) / dot(z, z));
    if abs(plane.z) <= 0.00001 * length(plane) { return vec2<f32>(0.0); }
    // NDC x/y到纹理UV有2倍尺度，UV的y向下。
    return vec2<f32>(-2.0 * plane.x, 2.0 * plane.y) / plane.z;
}

// 3×3 双线性 PCF 覆盖 4×4 个不同纹素。合并重复权重后，每个纹素只读一次，
// 在实际纹素中心比较接收平面深度，避免低角度光下统一斜率补偿吞掉接触阴影。
// 同一横向接收平面覆盖四行。每个纹素仍以自身深度比较，保留原累加顺序。
struct ShadowFootprint { a:vec4<f32>, b:vec4<f32>, c:vec4<f32>, d:vec4<f32> }
fn cascade_row(stored:vec4<f32>, x_depth:vec4<f32>,
    depth:f32, y_depth:f32, wx:vec4<f32>)->f32 {
    let reference=min(vec4<f32>(1.0),vec4<f32>(depth)+(x_depth+vec4<f32>(y_depth)));
    let w=select(vec4<f32>(0.0),wx,reference<=stored);
    return ((w.x+w.y)+w.z)+w.w;
}

fn cascade_plane_pcf(cascade: u32, uv: vec2<f32>, depth: f32, gradient: vec2<f32>) -> f32 {
    let size = f32(shadow_csm.counts.y);
    let last = vec4<i32>(i32(shadow_csm.counts.y) - 1);
    let center = uv * size - 0.5;
    let at = vec2<i32>(floor(center));
    let offsets=vec4<i32>(-1,0,1,2);
    let x=clamp(vec4<i32>(at.x)+offsets,vec4<i32>(0),last);
    let y=clamp(vec4<i32>(at.y)+offsets,vec4<i32>(0),last);
    let slope=gradient/size;
    let dx=(vec4<f32>(x)-vec4<f32>(center.x))*slope.x;
    let dy=(vec4<f32>(y)-vec4<f32>(center.y))*slope.y;
    let phase = fract(center);
    let wx = vec4<f32>(1.0 - phase.x, 1.0, 1.0, phase.x);
    let block=cascade_block(i32(cascade),at,size,x,y);
    let a=cascade_row(block.a,dx,depth,dy.x,wx);
    let b=cascade_row(block.b,dx,depth,dy.y,wx);
    let c=cascade_row(block.c,dx,depth,dy.z,wx);
    let d=cascade_row(block.d,dx,depth,dy.w,wx);
    return (((a*(1.0-phase.y)+b)+c)+d*phase.y)/9.0;
}

fn cascade_visibility(world: vec3<f32>, normal: vec3<f32>, light: vec3<f32>,
    cascade: u32) -> f32 {
    let bias = shadow_csm.bias_texel[cascade];
    let grazing = 1.0 - clamp(dot(normal, light), 0.0, 1.0);
    let receiver = world + normal * (bias.x * bias.z * grazing);
    let clip = shadow_csm.light_view_projections[cascade] * vec4<f32>(receiver, 1.0);
    if clip.w <= 0.0 { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))
        || ndc.z < 0.0 || ndc.z > 1.0 { return 1.0; }
    let gradient = cascade_depth_gradient(shadow_csm.light_view_projections[cascade], normal);
    return cascade_plane_pcf(cascade, uv, ndc.z - bias.x * bias.y * bias.w, gradient);
}

fn shadow_visibility(world: vec3<f32>, normal: vec3<f32>, light: vec3<f32>) -> f32 {
    if scene.shadow_params.x < 0.5 { return 1.0; }
    let depth = dot(world - scene.camera_position.xyz, shadow_csm.camera_forward.xyz);
    if depth < shadow_csm.fade.z || depth > shadow_csm.fade.x { return 1.0; }
    let count = shadow_csm.counts.x;
    // 有效切分单调且最多四级，前三个比较同时计算。未使用的分量不得影响有效层。
    let past=vec3<f32>(depth)>shadow_csm.split_far.xyz;
    let steps=select(vec3<u32>(0u),vec3<u32>(1u),past & (vec3<u32>(1u,2u,3u)<vec3<u32>(count)));
    let cascade=steps.x+steps.y+steps.z;
    var visibility = cascade_visibility(world, normal, light, cascade);
    if cascade + 1u < count {
        let start = shadow_csm.blend_start[cascade];
        let end = shadow_csm.split_far[cascade];
        if end > start && depth >= start {
            let next = cascade_visibility(world, normal, light, cascade + 1u);
            visibility = mix(visibility, next, clamp((depth - start) / (end - start), 0.0, 1.0));
        }
    }
    let fade_span = shadow_csm.fade.x - shadow_csm.fade.y;
    if fade_span > 0.0 && depth >= shadow_csm.fade.y {
        visibility = mix(visibility, 1.0, clamp((depth - shadow_csm.fade.y) / fade_span, 0.0, 1.0));
    }
    return visibility;
}
