//! f32里的半精度运算与f16语言类型是不同能力；冷语义准入不冒设备授权。
use super::*;
#[test]
fn module_baseline_rejects_half_in_f32_and_explicit_target_does_not_enable_f16_types() {
    for expression in [
        "quantizeToF16(input_values[0])",
        "f32(pack2x16float(vec2f(input_values[0],0.5)))",
        "unpack2x16float(u32(input_values[0])).x",
    ] {
        let source = format!(
            "@group(0) @binding(0) var<storage,read> input_values:array<f32>; @group(0) @binding(1) var<storage,read_write> output_values:array<f32>; @compute @workgroup_size(1) fn main(){{output_values[0]={expression};}}"
        );
        let error =
            compile_shader_module(&source, "baseline零目标.wgsl", &Default::default()).unwrap_err();
        assert!(
            error.message.contains("SHADER_FLOAT16_IN_FLOAT32"),
            "{error}"
        );
        let qualified = native(&source);
        assert_eq!(qualified.target().naga29_bits(), 1 << 28);
        assert_eq!(qualified.target().naga29_bits() & (1 << 26), 0);
        specialize_shader_stage(&qualified, "main", &[], Default::default()).unwrap();
    }
    let source = "enable f16; @group(0) @binding(0) var<storage,read_write> output_values:array<f32>; @compute @workgroup_size(1) fn main(){let half_value:f16=0.5h;output_values[0]=f32(half_value);}";
    assert!(compile_shader_module(source, "没有f16类型授权.wgsl", &options()).is_err());
}
