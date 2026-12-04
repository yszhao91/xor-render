//! 原生全局 const 与 Python 同一求值 Owner；vector 结果按独立整数常识逐分量断言。
use crate::shader_module::*;
#[test]
fn native_global_const_extract_insert_vectors_are_folded_to_exact_words() {
    let source = r#"
const EXTRACTED=extractBits(vec4<i32>(-8,-1,0,8),1u,3u);
const INSERTED=insertBits(vec4<u32>(0u),vec4<u32>(1u,2u,3u,0xffffffffu),8u,4u);
@group(0) @binding(0) var<storage,read_write> output:array<u32>;
@compute @workgroup_size(1) fn main(){
 output[0]=u32(EXTRACTED.x);output[1]=u32(EXTRACTED.y);
 output[2]=u32(EXTRACTED.z);output[3]=u32(EXTRACTED.w);
 output[4]=INSERTED.x;output[5]=INSERTED.y;output[6]=INSERTED.z;output[7]=INSERTED.w;
}
"#;
    let program = compile_shader_module(source, "常量向量.wgsl", &Default::default()).unwrap();
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let expected = [
        (-4i32) as u32,
        u32::MAX,
        0,
        (-4i32) as u32,
        256,
        512,
        768,
        3840,
    ];
    assert_eq!(super::cpu::actual_words(&stage), expected);
}
