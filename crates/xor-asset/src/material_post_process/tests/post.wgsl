struct ScenePostView {
    rect: vec4<u32>,
    atlas_extent: vec2<u32>,
    flags: u32,
    padding: u32,
    hdr_units: vec4<f32>,
}
@group(0) @binding(0) var color: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_2d<f32>;
@group(0) @binding(2) var<uniform> view: ScenePostView;
@vertex fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = clamp(vec2<i32>(p.xy), vec2<i32>(view.rect.xy), vec2<i32>(view.rect.xy + view.rect.zw) - vec2<i32>(1));
    let c = textureLoad(color, pixel, 0);
    let z = textureLoad(depth, pixel, 0).r;
    return vec4<f32>(c.rgb * select(0.5, 2.0, z > 0.5), c.a);
}
