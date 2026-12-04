//! 全局const与override默认值都走原生Naga求值，断言独立整数oracle而非生成文本。
use super::*;
#[test]
fn pack_normalized_global_constants_follow_independent_integer_rational_rounding() {
    let values = [-2.0, -1.0, -0.5, -0.0, 0.0, 0.00390625, 0.25, 0.5, 1.0, 2.0];
    let mut source = String::new();
    let mut expected = Vec::new();
    for (bits, width) in [(8, 4), (16, 2)] {
        for signed in [false, true] {
            for start in 0..values.len() {
                let input = (0..width)
                    .map(|i| values[(start + i) % values.len()])
                    .collect::<Vec<_>>();
                let name = format!("pack{width}x{bits}{}norm", if signed { "s" } else { "u" });
                let args = input
                    .iter()
                    .map(|v| format!("{v:.9}f"))
                    .collect::<Vec<_>>()
                    .join(",");
                source.push_str(&format!(
                    "const V{}={name}(vec{width}f({args}));\n",
                    expected.len()
                ));
                expected.push(oracle::pack(&input, bits, signed));
            }
        }
    }
    source.push_str("@group(0) @binding(0) var<storage,read_write> output:array<u32>; @compute @workgroup_size(1) fn main(){");
    for i in 0..expected.len() {
        source.push_str(&format!("output[{i}]=V{i};"));
    }
    source.push('}');
    assert_eq!(words(&native(&source)), expected);
}
#[test]
fn python_integer_pack_overloads_and_unpacks_keep_signed_bits_and_clamp_distinct() {
    let exprs = [
        ("pack4xI8(ivec4(-129,-128,127,256))", 0x007f807fu32),
        ("pack4xI8Clamp(ivec4(-129,-128,127,256))", 0x7f7f8080),
        ("pack4xU8(uvec4(0,255,256,511))", 0xff00ff00),
        ("pack4xU8Clamp(uvec4(0,255,256,511))", 0xffffff00),
        ("u32(unpack4xI8(u32(0x807fff01)).y)", u32::MAX),
        ("unpack4xU8(u32(0x807fff01)).w", 128),
    ];
    let mut source =
        String::from("output:array[u32]=storage(group=0,binding=0,access=\"read_write\")\n");
    for (i, (expression, _)) in exprs.iter().enumerate() {
        source.push_str(&format!("V{i}:u32=override({expression},id={i})\n"));
    }
    source.push_str("@compute(workgroup_size=(1,1,1))\ndef main()->None:\n");
    for i in 0..exprs.len() {
        source.push_str(&format!("    output[{i}]=V{i}\n"));
    }
    assert_eq!(words(&python(&source)), exprs.map(|(_, value)| value));
}
#[test]
fn half_pack_and_quantize_preserve_rte_negative_zero_extrema_and_subnormal_constant_bits() {
    let values = [
        0.0,
        -0.0,
        f32::from_bits(0x3f80_1000), // 1 + 2^-11：binary16恰好半格，保精确f32输入。
        f32::from_bits(0x3f80_3000), // 1 + 3*2^-11：相邻奇数尾数的半格。
        -2.75,
        65504.0,
        -65504.0,
        f32::from_bits(0x3380_0000), // 2^-24：binary16最小正subnormal。
    ];
    let mut source = String::new();
    let mut expected = Vec::new();
    for (i, &a) in values.iter().enumerate() {
        let b = values[(i + 1) % values.len()];
        source.push_str(&format!(
            "const V{i}=pack2x16float(vec2f({a:.30}f,{b:.30}f));\n"
        ));
        expected.push(u32::from(oracle::half(a)) | (u32::from(oracle::half(b)) << 16));
    }
    source.push_str("const Q=quantizeToF16(vec4f(1.00048828125,-0.0,-2.75,65504.0));\nconst U=unpack2x16float(0xc1803c00u);\n@group(0) @binding(0) var<storage,read_write> output:array<u32>; @compute @workgroup_size(1) fn main(){");
    for i in 0..values.len() {
        source.push_str(&format!("output[{i}]=V{i};"));
    }
    source.push('}');
    assert_eq!(words(&native(&source)), expected);
    let floats = native(
        "const Q=quantizeToF16(vec4f(1.00048828125,-0.0,-2.75,65504.0)); const U=unpack2x16float(0xc1803c00u); @group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){output[0]=Q.x;output[1]=Q.y;output[2]=Q.z;output[3]=Q.w;output[4]=U.x;output[5]=U.y;}",
    );
    assert_eq!(
        words(&floats),
        [1.0f32, -0.0, -2.75, 65504.0, 1.0, -2.75].map(f32::to_bits)
    );
}
#[test]
fn geometric_const_vectors_use_same_official_dot_composition_and_total_internal_reflection() {
    let source = "const A=faceForward(vec3f(1,2,3),vec3f(0,-1,0),vec3f(0,1,0)); const B=reflect(vec2f(1,-1),vec2f(0,1)); const C=refract(vec2f(0.8,-0.6),vec2f(0,1),2.0); @group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){output[0]=A.z;output[1]=B.y;output[2]=C.x;}";
    assert_eq!(words(&native(source)), [3.0f32, 1.0, 0.0].map(f32::to_bits));
}
