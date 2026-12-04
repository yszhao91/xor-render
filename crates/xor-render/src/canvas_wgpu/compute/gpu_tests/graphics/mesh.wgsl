struct Varyings {
    @builtin(position) position:vec4<f32>,
    @location(0) @interpolate(flat) color:vec4<f32>,
}
@vertex
fn vs(@location(0) position:vec3<f32>,@location(1) color:vec4<f32>)->Varyings {
    return Varyings(vec4<f32>(position,1.0),color);
}
@fragment
fn fs(value:Varyings)->@location(0) vec4<f32> {
    return value.color;
}
