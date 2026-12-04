//! 原生合同负控和独立Naga重解析链接；不把CPU验证称为GPU执行。
use super::*;
mod diagnostics;
mod frame_inputs;
mod input_usage;
mod parameters;

const SIMPLE: &str = r#"
fn material(input: XorSurfaceInput, p: XorMaterialParameters) -> XorSurface {
    var result = XorSurface();
    result.emissive = p.emissive_color * p.emissive_strength + input.world_position * 0.0;
    result.roughness = p.roughness;
    result.connected = 12u;
    return result;
}
"#;

fn error(source: &str) -> NativeWgslDiagnostic {
    compile(source, "测试.wgsl", &Default::default()).unwrap_err()
}

#[test]
fn native_retains_dynamic_loop_bool_int_matrix_array_and_helper() {
    let source = r#"
const gain = 2.0;
override bias: f32 = 0.5;
fn helper(value: vec2<f32>) -> vec2<f32> {
    let matrix = mat2x2<f32>(1.0, 2.0, 3.0, 4.0);
    return matrix * value;
}
fn material(input: XorSurfaceInput, p: XorMaterialParameters) -> XorSurface {
    var values = array<f32, 4>(1.0, 2.0, 3.0, 4.0);
    let count = min(u32(max(p.roughness, 0.0)), 4u);
    var sum = bias;
    for (var index = 0u; index < count; index += 1u) {
        let enabled: bool = values[index] > 0.0;
        if enabled { sum += values[index] * gain; }
    }
    var result = XorSurface();
    result.emissive = vec3<f32>(helper(input.uv0), sum);
    result.connected = 8u;
    return result;
}
"#;
    let program = compile(source, "dynamic.wgsl", &Default::default()).unwrap();
    assert_eq!(program.author_source(), source);
    assert!(program.reflection().has_loops);
    assert!(program.reflection().stages.fragment);
    assert_eq!(program.reflection().static_sample_expressions, 0);
    assert!(program.emission().unwrap().source.contains("loop"));
    assert!(program.emission().unwrap().source.contains("override"));
    let emitted = compiler::parse(&program.emission().unwrap().source).unwrap();
    assert!(emitted.types.iter().any(|(_, ty)| matches!(
        ty.inner,
        naga::TypeInner::Matrix {
            columns: naga::VectorSize::Bi,
            rows: naga::VectorSize::Bi,
            ..
        }
    )));
    assert!(emitted.types.iter().any(|(_, ty)| matches!(ty.inner,
        naga::TypeInner::Array { size:naga::ArraySize::Constant(size), .. } if size.get() == 4)));
}

#[test]
fn native_is_not_limited_to_256_graph_instructions() {
    let mut source = String::from(
        "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {var x=p.roughness;\n",
    );
    for _ in 0..400 {
        source.push_str("x = sin(x) + p.metallic;\n");
    }
    source.push_str("var r=XorSurface();r.roughness=x;r.connected=4u;return r;}");
    let program = compile(&source, "large.wgsl", &Default::default()).unwrap();
    assert!(program.reflection().ir_items > 256);
}

#[test]
fn ir_prefix_links_modules_with_same_author_symbols_and_keeps_export_names() {
    let source = format!(
        "struct AuthorValue {{ scalar:f32 }}\nconst gain=2.0;\noverride bias:f32=0.5;\n\
         fn helper(x:f32)->AuthorValue {{return AuthorValue(x*gain+bias);}}\n{}",
        SIMPLE.replace("p.roughness;", "helper(p.roughness).scalar;")
    );
    let first = compile(&source, "first.wgsl", &Default::default()).unwrap();
    let second_source = source.replace("12u", "4u");
    let second = compile(&second_source, "second.wgsl", &Default::default()).unwrap();
    assert_ne!(first.digest(), second.digest());
    assert_ne!(
        first.emission().unwrap().exports.material,
        second.emission().unwrap().exports.material
    );
    let combined = format!(
        "{}\n{}",
        first.emission().unwrap().source,
        second.emission().unwrap().source
    );
    let module = compiler::parse(&combined).unwrap();
    compiler::validate(&module).unwrap();
    for program in [first, second] {
        let exports = &program.emission().unwrap().exports;
        assert!(
            module
                .functions
                .iter()
                .any(|(_, f)| f.name.as_ref() == Some(&exports.material))
        );
        assert!(
            module
                .types
                .iter()
                .any(|(_, t)| t.name.as_ref() == Some(&exports.surface))
        );
    }
}

#[test]
fn source_identity_is_deterministic_and_capacity_is_separate() {
    let first = compile(SIMPLE, "one.wgsl", &Default::default()).unwrap();
    let second = compile(SIMPLE, "two.wgsl", &Default::default()).unwrap();
    assert_eq!(first, second);
    let options = NativeWgslOptions {
        limits: NativeWgslLimits {
            max_ir_items: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        compile(SIMPLE, "small.wgsl", &options).unwrap_err().kind,
        NativeWgslDiagnosticKind::Budget
    );
}

#[test]
fn rejects_wrong_signature_entry_points_stage_and_uniformity_override() {
    assert_eq!(
        error("fn material()->f32{return 1.0;}").kind,
        NativeWgslDiagnosticKind::Signature
    );
    assert_eq!(
        error("@compute @workgroup_size(1) fn material(){}").kind,
        NativeWgslDiagnosticKind::Stage
    );
    assert_eq!(
        error(&SIMPLE.replace("var result", "workgroupBarrier(); var result")).kind,
        NativeWgslDiagnosticKind::Stage
    );
    assert_eq!(
        error(&SIMPLE.replace("var result", "if input.uv0.x > 0.0 {discard;} var result")).kind,
        NativeWgslDiagnosticKind::Stage
    );
    assert_eq!(
        error(&format!("diagnostic(off,derivative_uniformity);\n{SIMPLE}")).kind,
        NativeWgslDiagnosticKind::Validation
    );
    let derivative = compile(
        &SIMPLE.replace("p.roughness;", "dpdx(p.roughness);"),
        "uniform.wgsl",
        &Default::default(),
    )
    .unwrap();
    assert!(derivative.reflection().has_derivatives);
    assert!(derivative.reflection().stages.fragment);
}

#[test]
fn rejects_unbound_wrong_resource_and_capability_without_fake_fallback() {
    assert_eq!(
        error(&format!(
            "@group(1) @binding(0) var tex:texture_2d<f32>;\n{SIMPLE}"
        ))
        .kind,
        NativeWgslDiagnosticKind::Resource
    );
    assert_eq!(
        error(&format!("var<private> value:f32;\n{SIMPLE}")).kind,
        NativeWgslDiagnosticKind::Resource
    );
    assert!(
        error(&format!("enable f16;\nconst x:f16=1.0h;\n{SIMPLE}"))
            .message
            .contains("解析")
    );
}

#[test]
fn explicit_resource_reflection_requires_authorized_types_and_reports_real_uses() {
    let source = format!(
        r#"
@group(1) @binding(2) var tex:texture_2d<f32>;
@group(1) @binding(3) var smp:sampler;
{}"#,
        SIMPLE.replace(
            "p.roughness;",
            "textureSampleGrad(tex,smp,input.uv0,input.uv0_dx,input.uv0_dy).x;"
        )
    );
    let mut options = NativeWgslOptions {
        resources: vec![
            NativeWgslResourceBinding {
                group: 1,
                binding: 2,
                kind: NativeWgslResourceKind::Texture2dFloat,
            },
            NativeWgslResourceBinding {
                group: 1,
                binding: 3,
                kind: NativeWgslResourceKind::Sampler,
            },
        ],
        ..Default::default()
    };
    let program = compile(&source, "resource.wgsl", &options).unwrap();
    assert_eq!(program.reflection().resources.len(), 2);
    assert!(
        program
            .reflection()
            .resources
            .iter()
            .all(|r| r.used_by_material)
    );
    assert_eq!(program.reflection().static_sample_expressions, 1);
    options.resources[0].kind = NativeWgslResourceKind::Sampler;
    assert_eq!(
        compile(&source, "bad.wgsl", &options).unwrap_err().kind,
        NativeWgslDiagnosticKind::Resource
    );
}

#[test]
fn unicode_diagnostic_maps_to_original_source_and_stable_filename() {
    let diagnostic = error("// 中文说明\nfn material( {");
    assert_eq!(diagnostic.filename, "测试.wgsl");
    assert_eq!(diagnostic.line, 2);
    assert!(diagnostic.column > 1);
}
