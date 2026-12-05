// 仅测试观察器：原production SceneInput/load_instance，额外location14只读保留zw。
// 前128B浮点经bitcast保原位；两个层位由u32 vertex fetch直达u32输出。
struct AttributesProbeOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) model_0: vec4<u32>,
    @location(1) @interpolate(flat) model_1: vec4<u32>,
    @location(2) @interpolate(flat) model_2: vec4<u32>,
    @location(3) @interpolate(flat) model_3: vec4<u32>,
    @location(4) @interpolate(flat) normal_0: vec4<u32>,
    @location(5) @interpolate(flat) normal_1: vec4<u32>,
    @location(6) @interpolate(flat) normal_2: vec4<u32>,
    @location(7) @interpolate(flat) tint: vec4<u32>,
    @location(8) @interpolate(flat) layers: vec4<u32>,
}
@vertex
fn e51_attributes(input: SceneInput, @location(14) padding: vec2<u32>,
    @builtin(vertex_index) index: u32) -> AttributesProbeOutput {
    let instance = load_instance(input, input.instance_slot);
    let triangle = array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));
    return AttributesProbeOutput(vec4<f32>(triangle[index],0.0,1.0),
        bitcast<vec4<u32>>(instance.model_0),bitcast<vec4<u32>>(instance.model_1),
        bitcast<vec4<u32>>(instance.model_2),bitcast<vec4<u32>>(instance.model_3),
        bitcast<vec4<u32>>(instance.normal_0),bitcast<vec4<u32>>(instance.normal_1),
        bitcast<vec4<u32>>(instance.normal_2),bitcast<vec4<u32>>(instance.tint),
        vec4<u32>(instance.layers,instance.lighting_layers,padding));
}
@fragment
fn e51_attribute_words(input: AttributesProbeOutput) -> @location(0) vec4<u32> {
    let blocks = array<vec4<u32>,9>(input.model_0,input.model_1,input.model_2,input.model_3,
        input.normal_0,input.normal_1,input.normal_2,input.tint,input.layers);
    return blocks[min(u32(input.position.x),8u)];
}
