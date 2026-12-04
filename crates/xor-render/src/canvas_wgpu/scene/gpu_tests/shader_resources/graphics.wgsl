struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var nearest_sampler: sampler;
@group(0) @binding(2) var volume: texture_3d<f32>;
@vertex fn native_vertex(@builtin(vertex_index) index: u32) -> Varyings {
    let corners = array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0), vec2<f32>(3.0,-1.0), vec2<f32>(-1.0,3.0));
    let p = corners[index];
    return Varyings(vec4<f32>(p,0.0,1.0), p*0.5+0.5);
}
@fragment fn native_fragment(value: Varyings) -> @location(0) vec4<f32> {
    let two_d = textureSample(image,nearest_sampler,value.uv);
    let three_d = textureSampleLevel(volume,nearest_sampler,vec3<f32>(value.uv,0.5),0.0);
    return two_d*0.5+three_d*0.5;
}
