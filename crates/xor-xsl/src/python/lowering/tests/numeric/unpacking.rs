//! 解包端点由固定位布局独立给值；非端点GPU按WGSL的3ULP限制验收。
use super::*;
#[test]
fn normalized_unpack_constant_endpoints_and_signed_minimum_are_exact() {
    let program = native(
        "const A=unpack4x8snorm(0x7f008080u);const B=unpack4x8unorm(0xff00ff00u);const C=unpack2x16snorm(0x7fff8000u);const D=unpack2x16unorm(0xffff0000u); @group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){output[0]=A.x;output[1]=A.y;output[2]=A.z;output[3]=A.w;output[4]=B.x;output[5]=B.y;output[6]=B.z;output[7]=B.w;output[8]=C.x;output[9]=C.y;output[10]=D.x;output[11]=D.y;}",
    );
    assert_eq!(
        words(&program),
        [
            -1.0f32, -1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, -1.0, 1.0, 0.0, 1.0
        ]
        .map(f32::to_bits)
    );
}
#[test]
fn nonfinite_half_encodings_are_const_errors_without_rejecting_runtime_unpack() {
    for value in [0x7c00u32, 0xfc00, 0x7e00, 0x7fff] {
        let source = format!(
            "const V=unpack2x16float({value}u); @group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){{output[0]=V.x;}}"
        );
        assert!(
            compile_shader_module(&source, "非有限half常量.wgsl", &Default::default()).is_err()
        );
    }
    let program = native(
        "@id(7) override B:u32=0u; @group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){let runtime_bits=B;output[0]=unpack2x16float(runtime_bits).x;}",
    );
    let value = ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::U32(0x7c00),
    };
    specialize_shader_stage(&program, "main", &[value], Default::default()).unwrap();
}
#[test]
fn select_const_scalar_vector_and_bool_masks_are_native_overloads_not_python_conditional() {
    let program = python(
        "V0:u32=override(select(u32(3),u32(7),True),id=0)\nV1:i32=override(select(ivec2(-3,9),ivec2(8,-2),bvec2(True,False)).y,id=1)\nV2:bool=override(select(False,True,True),id=2)\noutput:array[u32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=V0\n    output[1]=u32(V1)\n    output[2]=u32(V2)\n",
    );
    assert_eq!(words(&program), [7, 9, 1]);
}
