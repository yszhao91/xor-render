//! 原standard.xsl每个函数均被真实调用并经过共同后端，不复制模板实现。
use super::*;
#[test]
fn every_standard_function_lowers_from_original_python_source() {
    let calls = [
        "vec3(saturate(1.2))",
        "vec3(uv_transform(uv(),2.0,vec2(0.1)).x)",
        "vec3(uv_rotate(uv(),0.7,vec2(0.5)).x)",
        "vec3(uv_pan(uv(),vec2(0.125,-0.25),time_seconds()),0.0)",
        "vec3(flipbook_uv(uv(),u32(3),u32(2),u32(2)),0.0)",
        "vec3(remap(0.4,0.0,1.0,0.2,0.8))",
        "vec3(smoothstep(0.4,0.0,1.0))",
        "vec3(band_mask(uv().x,0.0,0.25,0.75,1.0))",
        "vec3(radial_mask(uv(),vec2(0.5),0.25,0.5),radial_mask(world_position(),vec3(0.0),2.0,4.0),0.0)",
        "vec3(slope_mask(safe_normalize(vec3(uv().x,0.0,1.0)),vec3(0.0,0.0,1.0),0.25,0.75))",
        "vec3(luminance(vec3(0.2)))",
        "desaturate(vec3(0.2,0.3,0.4),0.5)",
        "tint_color(vec3(0.2),vec3(1.0),0.5)",
        "adjust_contrast(vec3(0.2),1.3,0.5)",
        "blend_multiply(vec3(0.3),vec3(0.5),0.7)",
        "blend_screen(vec3(0.3),vec3(0.5),0.7)",
        "vec3(distance(vec3(0.0),vec3(1.0)))",
        "safe_normalize(vec3(0.0))",
        "decode_normal(vec3(0.5,0.5,1.0))",
        "normal_strength(vec3(0.1,0.1,1.0),0.8)",
        "blend_normal_whiteout(vec3(0.0,0.0,1.0),vec3(0.1,0.1,1.0))",
        "vec3(fresnel_schlick(0.5,0.04))",
        "triplanar_weights(vec3(1.0,2.0,3.0))",
        "triplanar(\"base_color\",vec3(uv().x,uv().y,0.0),vec3(0.0,0.0,1.0),1.0).rgb",
        "vec3(checker(uv()))",
    ];
    assert_eq!(crate::standard_functions().unwrap().len(), calls.len());
    for call in calls {
        let source = format!("def material():\n    return surface(base_color={call})\n");
        let program = compile(&source);
        assert!(
            program.as_wgsl().unwrap().reflection().function_count >= 2,
            "{call}"
        );
        assert_eq!(
            program.texture_mask(),
            u16::from(call.starts_with("triplanar(")),
            "{call}"
        );
        let lowered = crate::PythonFrontend
            .lower(&source, "standard.xsl")
            .unwrap();
        assert!(
            lowered.origins.iter().any(|origin| origin.standard),
            "{call}"
        );
    }
}
use crate::ShaderFrontend;
