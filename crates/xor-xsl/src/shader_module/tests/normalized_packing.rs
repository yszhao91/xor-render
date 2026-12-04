//! 同一已验证动态IR的真实writer回归；数值仍由原正常产品两API48词/guard复验。
use super::*;
const SOURCE: &str = r#"
@group(0) @binding(0) var<storage,read> source_values:array<vec4f>;
@group(0) @binding(1) var<storage,read_write> output_values:array<u32>;
var<private> call_count:u32;
fn next_value()->vec4f {call_count+=1u;return source_values[0];}
@compute @workgroup_size(1) fn main(){
 output_values[0]=pack4x8snorm(next_value());
 output_values[1]=pack4x8unorm(next_value());
 output_values[2]=pack2x16snorm(next_value().xy);
 output_values[3]=pack2x16unorm(next_value().xy);
 output_values[4]=call_count;
}
"#;
fn stage() -> SpecializedShaderStage {
    let module = compile(SOURCE);
    specialize_shader_stage(&module, "main", &[], Default::default()).unwrap()
}
#[test]
fn hlsl_normalized_pack_bias_floor_signed_mask_and_lane_order_are_explicit() {
    let stage = stage();
    let module = stage.naga29_module();
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(module)
    .unwrap();
    let options = naga::back::hlsl::Options::default();
    let pipeline = naga::back::hlsl::PipelineOptions {
        entry_point: Some((naga::ShaderStage::Compute, "main".into())),
    };
    let mut output = String::new();
    naga::back::hlsl::Writer::new(&mut output, &options, &pipeline)
        .write(module, &info, None)
        .unwrap();
    assert_eq!(output.matches("floor(0.5 + clamp(").count(), 12, "{output}");
    assert!(
        !output.contains("round(clamp("),
        "不能委托ties-even：{output}"
    );
    for suffix in [
        ") & 255) << 0",
        ") & 255) << 8",
        ") & 255) << 16",
        ") & 255) << 24",
        ") & 65535) << 0",
        ") & 65535) << 16",
    ] {
        assert!(
            output.contains(suffix),
            "漏有符号mask/位序：{suffix}\n{output}"
        );
    }
    assert_eq!(
        output.matches("next_value(").count(),
        5,
        "定义+四次真实调用，不能重复求值：{output}"
    );
}
#[test]
fn spirv_normalized_pack_has_floor_and_masked_bit_insertion_without_native_pack_or_int8() {
    let stage = stage();
    let module = stage.naga29_module();
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(module)
    .unwrap();
    let pipeline = naga::back::spv::PipelineOptions {
        shader_stage: naga::ShaderStage::Compute,
        entry_point: "main".into(),
    };
    let words =
        naga::back::spv::write_vec(module, &info, &Default::default(), Some(&pipeline)).unwrap();
    // 锁定SPIR-V SDK枚举：ExtInst12/Floor8/Pack54..57/BitFieldInsert201/Capability17/Int8 39。
    // 不新增SPIR-V解码器或依赖；仅按固定指令头检查此writer回归的实际输出。
    let mut cursor = 5;
    let mut floors = 0;
    let mut insertions = 0;
    while cursor < words.len() {
        let count = (words[cursor] >> 16) as usize;
        let opcode = words[cursor] & 0xffff;
        assert!(count > 0 && cursor + count <= words.len());
        let instruction = &words[cursor..cursor + count];
        if opcode == 12 {
            assert!(
                !(54..=57).contains(&instruction[4]),
                "不允许实现相关round的Pack指令"
            );
            floors += usize::from(instruction[4] == 8);
        }
        if opcode == 201 {
            insertions += 1;
        }
        if opcode == 17 {
            assert_ne!(instruction[1], 39, "不能为normalized额外要求Int8");
        }
        cursor += count;
    }
    assert_eq!(floors, 12);
    assert_eq!(insertions, 12);
}
