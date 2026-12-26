// 只在本帧最终胜出的材质上应用一次 SSAO。空背景和前向保留域不写 HDR。
@group(0) @binding(0) var fixed_light:texture_2d<f32>;
@group(0) @binding(1) var ambient_light:texture_2d<f32>;
@group(0) @binding(2) var ambient_ao:texture_2d<f32>;

@vertex fn vs_resolve(@builtin(vertex_index) index:u32)->@builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((index<<1u)&2u),f32(index&2u))*2.0-1.0,0.0,1.0);
}
struct Resolved { @location(0) color:vec4<f32>, @builtin(frag_depth) depth:f32, }
@fragment fn fs_resolve(@builtin(position) pos:vec4<f32>)->Resolved{
    let pixel=vec2<i32>(pos.xy);
    let fixed=textureLoad(fixed_light,pixel,0);
    if fixed.w==0.0 {discard;}
    let indirect=textureLoad(ambient_light,pixel,0);
    let ao=textureLoad(ambient_ao,pixel,0).x;
    return Resolved(vec4<f32>(encode_hdr(fixed.xyz+indirect.xyz*(indirect.w*ao)),1.0),max(fixed.w,0.0));
}
