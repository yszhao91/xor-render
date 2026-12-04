// 仅有界只读诊断使用；输入32B×32角点+16B，法线由原fine纹理取样。
struct MaterialProbeCorner {world:vec4<f32>,uv:vec4<f32>}
struct MaterialProbeInput {header:vec4<u32>,corners:array<MaterialProbeCorner,32>}
@group(3) @binding(0) var<uniform> material_probe_input:MaterialProbeInput;
@vertex fn vs_material_probe(@builtin(vertex_index) index:u32)->@builtin(position) vec4<f32>{
    let vertices=array<vec2<f32>,6>(vec2<f32>(-1.0,-1.0),vec2<f32>(1.0,-1.0),
        vec2<f32>(1.0,1.0),vec2<f32>(-1.0,-1.0),vec2<f32>(1.0,1.0),vec2<f32>(-1.0,1.0));
    return vec4<f32>(vertices[index],0.0,1.0);
}
