//! 按已验证typed导入身份链接原采样Owner；整数Load与作者LOD不复用梯度尾修正。
use super::super::sampling;
use xor_xsl::native_wgsl::{
    NativeWgslExports, NativeWgslTextureOperation as Op, SurfaceHostTextureBinding,
};

pub(super) fn wrapper(e: &NativeWgslExports, import: &SurfaceHostTextureBinding) -> String {
    let slot = import.slot.ordinal();
    let name = &import.name;
    let input = &e.input;
    let (matrix, texture, sampler, _) = sampling::slot_info(slot);
    let meta = sampling::source_mips(slot);
    let [uv0, uv1, uv0dx, uv0dy, uv1dx, uv1dy] = &e.input_uv_fields;
    match import.operation {
 Op::SampleGrad=>format!(
 "fn {name}(input:{input},uv:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,custom:u32)->vec4<f32>{{var raw=uv;var gx=dx;var gy=dy;if custom==0u{{let second={matrix}.tex_coord==1u;raw=select(input.{uv0},input.{uv1},second);gx=select(input.{uv0dx},input.{uv1dx},second);gy=select(input.{uv0dy},input.{uv1dy},second);}}let sampled=ag_sample_{slot}(raw,gx,gy,custom);if !sampled.valid{{return vec4<f32>(bitcast<f32>(select(0u,0x7fc00000u,!sampled.valid)));}}return sampled.value;}}\n"),
 Op::SampleLod=>format!(
 "fn {name}(input:{input},uv:vec2<f32>,lod:f32,custom:u32)->vec4<f32>{{var raw=uv;if custom==0u{{raw=select(input.{uv0},input.{uv1},{matrix}.tex_coord==1u);}}let c={matrix};let p=vec2<f32>(dot(c.row_x.xy,raw)+c.row_x.z,dot(c.row_y.xy,raw)+c.row_y.z);let valid=ag_finite2(p)&&ag_finite(lod);if !valid{{return vec4<f32>(bitcast<f32>(select(0u,0x7fc00000u,!valid)));}}let physical_lod=clamp(lod-f32({meta}.w),0.0,f32(textureNumLevels({texture})-1u));return textureSampleLevel({texture},{sampler},p,physical_lod);}}\n"),
 Op::LoadChecked=> {let result=&e.texture_load_result;format!(
 "fn {name}(coord:vec2<i32>,level:i32)->{result}{{let info={meta};if level<0||any(coord<vec2<i32>(0)){{return {result}(vec4<f32>(0.0),false);}}let source_level=u32(level);if source_level>=info.z||source_level<info.w{{return {result}(vec4<f32>(0.0),false);}}let physical_level=source_level-info.w;if physical_level>=textureNumLevels({texture}){{return {result}(vec4<f32>(0.0),false);}}let source_size=max(vec2<u32>(1u),info.xy>>vec2<u32>(source_level));let texel=vec2<u32>(coord);if any(texel>=source_size)||any(texel>=textureDimensions({texture},i32(physical_level))){{return {result}(vec4<f32>(0.0),false);}}return {result}(textureLoad({texture},coord,i32(physical_level)),true);}}\n")},
 Op::Size=>format!("fn {name}(level:i32)->vec2<u32>{{let info={meta};if level<0||u32(level)>=info.z{{return vec2<u32>(0u);}}return max(vec2<u32>(1u),info.xy>>vec2<u32>(u32(level)));}}\n"),
 Op::Levels=>format!("fn {name}()->u32{{return {meta}.z;}}\n"),
 }
}
