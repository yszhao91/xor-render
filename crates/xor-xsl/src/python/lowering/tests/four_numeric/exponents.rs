//! 独立整数dyadic表；e2=128不能先算f32的2^128，极负指数不能取负溢出。
use super::*;
#[test]
fn ldexp_const_scaling_keeps_boundary128_i32min_zero_subnormal_and_rounding() {
    let cases: [(u32, i32, u32); 12] = [
        (0x40300000, 3, 0x41b00000),
        (0xc0300000, -2, 0xbf300000),
        (0x3f000000, 128, 0x7f000000),
        (0x00800000, 128, 0x40800000),
        (0, 128, 0),
        (0x80000000, 128, 0x80000000),
        (0x3f800000, i32::MIN, 0),
        (0xbf800000, i32::MIN, 0x80000000),
        (0x00800000, -1, 0x00400000),
        (0x00800001, -1, 0x00400000),
        (0x00800003, -1, 0x00400002),
        (1, 126, 0x34000000),
    ];
    let mut declarations = String::new();
    let mut body = String::new();
    for (i, (bits, exponent, _)) in cases.iter().enumerate() {
        let exponent = if *exponent == i32::MIN {
            "(-2147483647i-1i)".to_string()
        } else {
            format!("{exponent}i")
        };
        declarations.push_str(&format!(
            "const C{i}=ldexp(bitcast<f32>({bits}u),{exponent});"
        ));
        body.push_str(&format!("output[{i}]=bitcast<u32>(C{i});"));
    }
    assert_eq!(
        words(&native(&native_output(&declarations, &body))),
        cases.map(|(_, _, expected)| expected)
    );
}
#[test]
fn ldexp_python_scalar_vector_calls_have_exact_heterogeneous_types() {
    for width in 1..=4 {
        let (value, exponent, pick) = if width == 1 {
            ("0.5".into(), "i32(128)".into(), "")
        } else {
            (
                format!("vec{width}(0.5)"),
                format!("ivec{width}(128)"),
                ".x",
            )
        };
        let declaration = format!("V:f32=override(ldexp({value},{exponent}){pick},id=7)\n");
        assert_eq!(
            words(&python(&python_output(
                &declaration,
                "    output[0]=bitcast[u32](V)\n"
            ))),
            [0x7f000000]
        );
    }
    let declaration = "source:array[f32]=storage(group=0,binding=0,access=\"read\")\n";
    python(&python_output(
        declaration,
        "    output[0]=bitcast[u32](ldexp(source[0],i32(128)))\n",
    ));
    for call in [
        "ldexp(1.0,u32(1))",
        "ldexp(vec2(1.0),i32(1))",
        "ldexp(1.0,ivec2(1))",
        "ldexp(vec3(1.0),ivec2(1))",
        "ldexp(i32(1),i32(1))",
        "ldexp(1.0)",
    ] {
        let source =
            format!("@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value={call}\n");
        assert!(
            compile_python_module(&source, "非法指数类型.xsl", &Default::default()).is_err(),
            "{call}"
        );
    }
}
#[test]
fn ldexp_vector_lanes_scale_independently() {
    let declarations =
        "const V=ldexp(vec4f(2.75,-2.75,0.5,bitcast<f32>(0x00800000u)),vec4i(3,-2,128,128));";
    assert_eq!(
        words(&native(&native_output(
            declarations,
            "output[0]=bitcast<u32>(V.x);output[1]=bitcast<u32>(V.y);output[2]=bitcast<u32>(V.z);output[3]=bitcast<u32>(V.w);"
        ))),
        [0x41b00000, 0xbf300000, 0x7f000000, 0x40800000]
    );
}
