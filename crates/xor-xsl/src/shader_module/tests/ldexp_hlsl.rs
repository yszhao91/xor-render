//! 真正同一Stage的HLSL writer合同；数值仍由同原正常产品114词及完整guards复验。
use super::*;
#[test]
fn hlsl_ldexp_uses_precise_split_for_scalar_and_all_vector_shapes_without_repeating_arguments() {
    let source = r#"
struct Case { mantissa:vec4f, exponent:vec4i }
@group(0) @binding(0) var<storage,read> values:array<Case>;
@group(0) @binding(1) var<storage,read_write> output_values:array<f32>;
var<private> count:u32;
fn next_mantissa()->vec4f{count+=1u;return values[0].mantissa;}
fn next_exponent()->vec4i{count+=1u;return values[0].exponent;}
fn naga_ldexp(x:f32,k:i32)->f32{return x+f32(k);}
@compute @workgroup_size(1) fn main(){
 output_values[0]=ldexp(next_mantissa().x,next_exponent().x);
 output_values[1]=ldexp(next_mantissa().xy,next_exponent().xy).x;
 output_values[2]=ldexp(next_mantissa().xyz,next_exponent().xyz).x;
 output_values[3]=ldexp(next_mantissa(),next_exponent()).x;
 output_values[4]=naga_ldexp(values[0].mantissa.x,values[0].exponent.x);
}
"#;
    let p = compile(source);
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let module = stage.naga29_module();
    // 沿既有normalized writer测试的观察方式，只取得序列化所需同IR ModuleInfo。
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
    for ty in ["float", "float2", "float3", "float4"] {
        assert_eq!(
            output.matches(&format!("{ty} naga_ldexp(")).count(),
            1,
            "{output}"
        );
        assert!(
            output.contains(&format!("precise {ty} result;")),
            "{output}"
        );
    }
    assert_eq!(output.matches(" = ldexp(value").count(), 10, "{output}");
    assert_eq!(
        output.matches(" > 127) ? 2.0 : 1.0)").count(),
        10,
        "{output}"
    );
    assert_eq!(
        output.matches("next_mantissa(").count(),
        5,
        "实参只能调用四次加定义：{output}"
    );
    assert_eq!(
        output.matches("next_exponent(").count(),
        5,
        "实参只能调用四次加定义：{output}"
    );
    assert!(
        output.contains("float gen_naga_ldexp("),
        "作者同名必须沿原Namer隔离：{output}"
    );
    assert_eq!(
        output.matches("gen_naga_ldexp(").count(),
        2,
        "隔离后的作者函数必须各有一次定义和调用：{output}"
    );
}
