//! 真实Naga签名、闭包和重新嵌入，保主材质上下文与遮罩分域。
use super::*;
const MATERIAL: &str = r#"
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    var result=XorSurface();
    result.emissive=vec3<f32>(input.time_seconds);
    result.connected=8u;
    return result;
}
"#;

fn compile_mask(mask: &str) -> Result<std::sync::Arc<NativeWgslProgram>, NativeWgslDiagnostic> {
    super::super::compile(
        &format!("{MATERIAL}\n{mask}"),
        "mask.wgsl",
        &Default::default(),
    )
}

#[test]
fn mask_is_optional_and_keeps_original_surface_emission() {
    let program = compile_mask("").unwrap();
    assert!(program.mask().is_none());
    assert!(program.reflection().uses_time_seconds);
    assert!(program.emission().unwrap().source.contains("time_seconds"));
}

#[test]
fn mask_emits_only_its_real_pure_closure_in_a_separate_namespace() {
    let program = compile_mask(
        r#"
const radius:f32=0.35;
fn ring(uv:vec2<f32>)->f32 {return select(0.0,1.0,length(uv-vec2<f32>(0.5))<radius);}
fn material_mask(uv:vec2<f32>)->f32 {return ring(uv);}
"#,
    )
    .unwrap();
    let mask = program.mask().unwrap();
    assert!(mask.uses_uv0);
    assert!(!mask.source.contains("XorSurfaceInput"));
    assert!(!mask.source.contains("time_seconds"));
    assert!(
        !mask
            .source
            .contains(&program.emission().unwrap().exports.material)
    );
    let host = format!(
        "{}\n{}\n@fragment fn test(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{{return vec4<f32>({}(uv));}}",
        program.emission().unwrap().source,
        mask.source,
        mask.function,
    );
    let module = compiler::parse(&host).unwrap();
    compiler::validate(&module).unwrap();
}

#[test]
fn constant_mask_has_no_uv_read() {
    // 作者显式零值结构字段被原Naga折成常量0，不是真实Host的时间读取。
    for expression in ["0.5", "XorSurfaceInput().time_seconds"] {
        let source = format!("fn material_mask(uv:vec2<f32>)->f32{{return {expression};}}");
        let program = compile_mask(&source).unwrap();
        let mask = program.mask().unwrap();
        assert!(!mask.uses_uv0);
        assert!(!mask.source.contains("XorSurfaceInput"));
        assert!(!mask.source.contains("time_seconds"));
    }
}

#[test]
fn mask_rejects_wrong_signature_ambient_input_derivatives_and_root_calls() {
    for mask in [
        "fn material_mask()->f32{return 0.5;}",
        "fn material_mask(uv:vec2<f32>)->vec2<f32>{return uv;}",
        "fn material_mask(uv:vec2<f32>)->f32{return dpdx(uv.x);}",
        "fn hidden(uv:vec2<f32>)->f32{return dpdy(uv.y);} fn material_mask(uv:vec2<f32>)->f32{return hidden(uv);}",
        "fn material_mask(uv:vec2<f32>)->f32{var captured=XorSurfaceInput();captured.time_seconds=uv.x;return captured.time_seconds;}",
        "fn capture(input:XorSurfaceInput)->f32{return input.time_seconds;} fn material_mask(uv:vec2<f32>)->f32{var captured=XorSurfaceInput();captured.time_seconds=uv.x;return capture(captured);}",
        "fn material_mask(uv:vec2<f32>)->f32{return material(XorSurfaceInput(),XorMaterialParameters()).roughness;}",
    ] {
        let error = match compile_mask(mask) {
            Err(error) => error,
            Ok(_) => panic!("不受支持的真实依赖被接受：{mask}"),
        };
        assert_eq!(error.filename, "mask.wgsl");
        assert!(error.line > 1, "{error}");
    }
}

#[test]
fn unused_author_resources_and_private_helpers_are_absent_from_mask_emission() {
    let source = format!(
        "@group(0) @binding(0) var image:texture_2d<f32>;\n{MATERIAL}\n\
         fn unrelated()->vec2<f32>{{return vec2<f32>(textureDimensions(image));}}\n\
         fn material_mask(uv:vec2<f32>)->f32{{return uv.x;}}"
    );
    let options = NativeWgslOptions {
        resources: vec![NativeWgslResourceBinding {
            group: 0,
            binding: 0,
            kind: NativeWgslResourceKind::Texture2dFloat,
        }],
        ..Default::default()
    };
    let program = super::super::compile(&source, "resources.wgsl", &options).unwrap();
    let mask = program.mask().unwrap();
    assert!(!mask.source.contains("@group"));
    assert!(!mask.source.contains("texture_2d"));
    assert!(!mask.source.contains("textureDimensions"));
    let source = source.replace("return uv.x;", "return unrelated().x;");
    let error = super::super::compile(&source, "resources.wgsl", &options).unwrap_err();
    assert_eq!(error.kind, Kind::Resource);
}
