//! 点积沿原packed_dot_product；独立四字节整数表抓符号扩展/返回类型/极值。
use super::*;
#[test]
fn packed_dot_original_evaluator_matches_independent_signed_and_unsigned_words() {
    let cases = [
        (0u32, 0u32, 0i32, 0u32),
        (u32::MAX, u32::MAX, 4, 260100),
        (0x80808080, 0x80808080, 65536, 65536),
        (0x7f7f7f7f, 0x80808080, -65024, 65024),
        (0x807fff01, 0x7f8002fe, -32516, 33276),
        (0x04030201, 0x08070605, 70, 70),
    ];
    let mut native_decls = String::new();
    let mut py_decls = String::new();
    let mut native_body = String::new();
    let mut py_body = String::new();
    let mut expected = Vec::new();
    for (i, (a, b, s, u)) in cases.iter().enumerate() {
        native_decls.push_str(&format!(
            "const S{i}=dot4I8Packed({a}u,{b}u);const U{i}=dot4U8Packed({a}u,{b}u);"
        ));
        py_decls.push_str(&format!("S{i}:i32=override(dot4I8Packed(u32({a}),u32({b})),id={})\nU{i}:u32=override(dot4U8Packed(u32({a}),u32({b})),id={})\n",i*2,i*2+1));
        native_body.push_str(&format!(
            "output[{}]=u32(S{i});output[{}]=U{i};",
            i * 2,
            i * 2 + 1
        ));
        py_body.push_str(&format!(
            "    output[{}]=u32(S{i})\n    output[{}]=U{i}\n",
            i * 2,
            i * 2 + 1
        ));
        expected.extend([*s as u32, *u]);
    }
    assert_eq!(
        words(&native(&native_output(&native_decls, &native_body))),
        expected
    );
    assert_eq!(
        words(&python(&python_output(&py_decls, &py_body))),
        expected
    );
}
#[test]
fn packed_dot_runtime_types_are_exact_and_language_extension_is_existing_naga_capability() {
    let decl = "requires packed_4x8_integer_dot_product; @group(0) @binding(0) var<storage,read> source:array<u32>;";
    native(&native_output(
        decl,
        "output[0]=u32(dot4I8Packed(source[0],source[1]));output[1]=dot4U8Packed(source[0],source[1]);",
    ));
    python(&python_output(
        "source:array[u32]=storage(group=0,binding=0,access=\"read\")\n",
        "    output[0]=u32(dot4I8Packed(source[0],source[1]))\n    output[1]=dot4U8Packed(source[0],source[1])\n",
    ));
    for call in [
        "dot4I8Packed(i32(1),u32(2))",
        "dot4U8Packed(uvec2(1),u32(2))",
        "dot4I8Packed(u32(1))",
    ] {
        let source =
            format!("@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value={call}\n");
        assert!(compile_python_module(&source, "非法点积.xsl", &Default::default()).is_err());
    }
}
