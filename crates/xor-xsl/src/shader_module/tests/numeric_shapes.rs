//! 正常产品已证实的vec2→vec4误接受，必须由共同Native Core拒绝。
use super::*;
#[test]
fn native_bitcast_rejects_same_width_scalar_vector_shape_change() {
    let source = r#"@group(0) @binding(0) var<storage,read> input_words: array<u32>;
@group(0) @binding(1) var<storage,read_write> output_words: array<u32>;
@compute @workgroup_size(1) fn main(){
  let v = bitcast<vec4<f32>>(vec2<u32>(input_words[0],input_words[1]));
  output_words[0] = bitcast<u32>(v.x);
}
"#;
    for target in ["f32", "vec3<f32>", "vec4<f32>"] {
        let invalid = source.replace("vec4<f32>", target);
        assert!(
            compile_shader_module(&invalid, "真实形状负控.wgsl", &Default::default()).is_err(),
            "{target}"
        );
    }
}
#[test]
fn native_bitcast_same_shape_scalar_and_vectors_keep_runtime_capability() {
    for width in 1..=4 {
        let (source, target, pick) = if width == 1 {
            ("input_words[0]".to_string(), "f32".to_string(), "v")
        } else {
            (
                format!("vec{width}<u32>(input_words[0])"),
                format!("vec{width}<f32>"),
                "v.x",
            )
        };
        let s = format!(
            "@group(0) @binding(0) var<storage,read> input_words:array<u32>; @group(0) @binding(1) var<storage,read_write> output_words:array<u32>; @compute @workgroup_size(1) fn main(){{let v=bitcast<{target}>({source});output_words[0]=bitcast<u32>({pick});}}"
        );
        compile_shader_module(&s, "同形正控.wgsl", &Default::default()).unwrap();
    }
}
