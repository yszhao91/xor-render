@group(0) @binding(0) var reactive_source: texture_multisampled_2d<f32>;
@vertex fn vs_reactive_resolve(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - vec2<f32>(1.0), 0.0, 1.0);
}
@fragment fn fs_reactive_resolve(@builtin(position) position: vec4<f32>) -> @location(0) f32 {
    var reactive = 0.0;
    for (var sample = 0u; sample < textureNumSamples(reactive_source); sample += 1u) {
        reactive = max(reactive, textureLoad(reactive_source, vec2<i32>(position.xy), i32(sample)).r);
    }
    return reactive;
}
