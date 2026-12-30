//! 仅由无纹理直射入口调用，独立于其它材质和阴影通道。
pub(super) fn specialize(source: &mut String, mode: &str) {
    let start = source.rfind("@fragment fn fs_scene(").expect("直射入口");
    let mut code = source.split_off(start);
    // with_thin_diffuse 要求作者底色贴图。eligible_batch 已逐批排除任何底色贴图。
    // 不能用双面标志代替此证明，也不能把此规则扩展到通用或有纹理路径。
    if !matches!(mode, "" | "legacy") {
        let thin = "select(0.0,1.0,material.coverage.w==1u)";
        assert_eq!(code.matches(thin).count(), 1);
        code = code.replace(thin, "0.0");
    }
    if cfg!(debug_assertions) && !mode.is_empty() {
        diagnose(&mut code, mode);
    }
    source.push_str(&code);
}

// 独立诊断保留生产 VS、indirect、场景布局和附件。仅在已知平板上替换单个输入。
fn diagnose(code: &mut String, mode: &str) {
    let change = |body: &mut String, a: &str, b: &str| {
        assert_eq!(body.matches(a).count(), 1, "直射诊断标记 {a}");
        *body = body.replace(a, b);
    };
    let row = "load_material_slot(input.route & 0x7fffffffu)";
    match mode {
        "legacy" | "opaque" => (),
        "slot" => change(code, row, "load_material_slot(0u)"),
        "unchecked" => change(code, row, "material_parameters[input.route & 0x7fffffffu]"),
        "noaa" => change(code, "geometric_specular_variance(input.normal)", "0.0"),
        "uniform" => {
            change(
                code,
                "view_direction(input.world)",
                "unit_direction(-input.world)",
            );
            change(
                code,
                "normalize(-scene.directional_direction.xyz)",
                "vec3f(0,0,1)",
            );
            *code = code.replace("scene.directional_radiance.xyz", "vec3f(3)");
        }
        "rowless" => {
            change(code, row, "MaterialParams()");
            // 自发光工具分支和受光分支各读一次，二者必须同步替换。
            assert_eq!(code.matches("material.base_color.rgb").count(), 2);
            *code = code.replace("material.base_color.rgb", "vec3f(0.15,0.55,0.8)");
            for (a, b) in [("material.pbr.x", "0.0"), ("material.pbr.y", "0.7")] {
                change(code, a, b);
            }
        }
        "flat" | "shared" | "table" | "bounded" => {
            code.truncate(code.find('{').unwrap() + 1);
            if mode == "flat" {
                code.push_str("return vec4f(1.0);\n}\n");
                return;
            }
            let load = match mode {
                "table" => "let mat=material_parameters[input.route & 0x7fffffffu];",
                "bounded" => "let mat=load_material_slot(input.route & 0x7fffffffu);",
                _ => "",
            };
            if load.is_empty() {
                code.push_str("let base=vec3f(0.15,0.55,0.8);let m=0.0;let r=0.7;");
            } else {
                code.push_str(load);
                code.push_str("let base=mat.base_color.rgb;let m=mat.pbr.x;let r=mat.pbr.y;");
            }
            code.push_str(r#"
    let n=stable_normalize(input.normal,vec3f(0,1,0));
    let v=unit_direction(-input.world);
    let light=evaluate_light(base,n,v,vec3f(0,0,1),vec3f(3),m,r,SpecularSurface(vec3f(0.04),vec3f(1),false));
    return vec4f(encode_hdr(light),1.0);
}
"#);
        }
        _ => panic!("未知直射诊断 {mode}"),
    }
}

#[test]
fn isolated_terms_validate_with_actual_bindings() {
    use crate::canvas_wgpu::scene::{alpha_coverage, fog, pipeline};
    let source = pipeline::shader_source_with_material_quality(
        true,
        true,
        false,
        crate::production::SpecularAaMode::Geometric,
    );
    let base = super::super::untextured::compose(
        fog::source::finalize(&alpha_coverage::source::compose(&source, true)),
        true,
    );
    for mode in [
        "",
        "legacy",
        "opaque",
        "slot",
        "unchecked",
        "noaa",
        "uniform",
        "rowless",
        "flat",
        "shared",
        "table",
        "bounded",
    ] {
        let mut src = base
            .replace("fn vs_scene_visible(", "fn full_vs_scene_visible(")
            .replace("fn fs_scene(", "fn full_fs_scene(");
        src.push_str(&super::without_rgb(include_str!("../sunlight.wgsl")));
        let original = src.clone();
        specialize(&mut src, mode);
        assert_eq!(src == original, matches!(mode, "" | "legacy"));
        let entry = src.rsplit_once("@fragment fn fs_scene(").unwrap().1;
        assert_eq!(
            entry.contains("material.coverage.w"),
            matches!(mode, "" | "legacy")
        );
        if mode.is_empty() {
            for part in [
                "load_material_slot(",
                "geometric_specular_variance(",
                "view_direction(",
                "evaluate_light(",
                "material.flags.y",
            ] {
                assert!(entry.contains(part));
            }
        }
        let module = wgpu::naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{mode}: {}", e.emit_to_string(&src)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
