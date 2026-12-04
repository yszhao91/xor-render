struct VertexOutput { @builtin(position) position:vec4f }
struct Parameters { exposure:f32, red_gain:f32, green_gain:f32, blue_gain:f32 }
@group(0) @binding(0) var image:texture_2d<f32>;
@group(0) @binding(1) var<uniform> parameters:Parameters;
@vertex fn vs(@builtin(vertex_index) index:u32)->VertexOutput {
    let positions=array(vec2f(-1.0,-1.0),vec2f(3.0,-1.0),vec2f(-1.0,3.0));
    return VertexOutput(vec4f(positions[index],0.0,1.0));
}
@fragment fn fs_pattern(value:VertexOutput)->@location(0) vec4f {
    let point=vec2u(value.position.xy);
    let red=1.0+f32(point.x%4u)*0.5+f32(point.y%2u)*0.25;
    let green=0.25+f32(point.y%4u)*0.5+f32(point.x%2u)*0.125;
    let blue=2.0+f32((point.x+2u*point.y)%4u)*0.25;
    let alpha=0.5+f32((point.x+point.y)%2u)*0.25;
    return vec4f(red,green,blue,alpha);
}
@fragment fn fs_transform(value:VertexOutput)->@location(0) vec4f {
    let color=textureLoad(image,vec2i(value.position.xy),0);
    return vec4f(color.b*parameters.exposure*parameters.red_gain,
                 color.r*parameters.exposure*parameters.green_gain,
                 color.g*parameters.exposure*parameters.blue_gain,color.a);
}
