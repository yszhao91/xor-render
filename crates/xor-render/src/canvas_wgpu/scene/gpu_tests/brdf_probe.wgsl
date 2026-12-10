// 与生产光栅使用同一BRDF函数；仅测试增加Storage输入输出。
struct Case { normal: vec4<f32>, view: vec4<f32>, light: vec4<f32>, base: vec4<f32>, radiance: vec4<f32> }
struct Result { terms: vec4<f32>, color: vec4<f32> }
@group(0) @binding(0) var<storage, read> cases: array<Case>;
@group(0) @binding(1) var<storage, read_write> results: array<Result>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&cases) { return; }
    let c = cases[id.x];
    let n = unit_direction(c.normal.xyz);
    let v = unit_direction(c.view.xyz);
    let l = unit_direction(c.light.xyz);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let nl = clamp(dot(n, l), 0.0, 1.0);
    var terms = vec4<f32>(0.0);
    if nv > 0.0 && nl > 0.0 {
        terms = vec4<f32>(distribution_ggx(n, unit_direction(v+l), c.normal.w),
            visibility_ggx_correlated(nv, nl, c.normal.w),
            visibility_times_cosine(nv, nl, c.normal.w), 0.0);
    }
    results[id.x] = Result(terms, vec4<f32>(evaluate_light(c.base.xyz, n, v, l,
        c.radiance.xyz, c.view.w, c.normal.w,
        SpecularSurface(vec3<f32>(0.04), vec3<f32>(1.0), false)), 0.0));
}
