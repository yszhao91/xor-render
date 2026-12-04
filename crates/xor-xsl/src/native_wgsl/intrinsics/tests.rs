//! 覆盖实际导入身份、调用闭包和声明范围，不把类型桩当作真实GPU采样。
use super::*;
use crate::native_wgsl::{compile, compiler};
mod resources;

fn material(body: &str) -> String {
    format!(
        "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();{body}r.connected=4u;return r;}}"
    )
}

#[test]
fn every_slot_keeps_typed_identity_after_naga_writer_numeric_name_rules() {
    for slot in SLOTS {
        let ordinal = slot.ordinal();
        let source = material(&format!(
            "r.roughness=xsl_sample_{ordinal}(i,vec2<f32>(0.0),vec2<f32>(0.0),vec2<f32>(0.0),0u).x;"
        ));
        let program = compile(&source, "import.wgsl", &Default::default()).unwrap();
        assert_eq!(program.reflection().texture_mask, 1 << ordinal);
        assert_eq!(program.reflection().default_uv_mask, 1 << ordinal);
        assert!(!program.reflection().stages.vertex);
        assert!(!program.reflection().stages.compute);
        let emitted = program.emission().unwrap();
        assert_eq!(emitted.imports.len(), 1);
        let import = &emitted.imports[0];
        assert_eq!(import.slot, slot);
        let declaration = &emitted.source[import.range.clone()];
        assert!(declaration.starts_with(&format!("fn {}(", import.name)));
        assert!(declaration.trim_end().ends_with('}'));
        let parsed = compiler::parse(&emitted.source).unwrap();
        let (_, input) = parsed
            .types
            .iter()
            .find(|(_, t)| t.name.as_ref() == Some(&emitted.exports.input))
            .unwrap();
        let naga::TypeInner::Struct { members, .. } = &input.inner else {
            panic!("输入必须为真实Struct")
        };
        for (index, name) in emitted.exports.input_uv_fields.iter().enumerate() {
            assert_eq!(members[index].name.as_ref(), Some(name));
        }
        assert_eq!(parsed.functions.len(), 2, "只有material与实际被调的导入");
    }
}

#[test]
fn explicit_coordinates_and_unused_helper_do_not_request_default_uv_or_resources() {
    let helper = "fn unused(i:XorSurfaceInput)->vec4<f32>{return xsl_sample_14(i,vec2<f32>(0.0),vec2<f32>(0.0),vec2<f32>(0.0),0u);}";
    let source = format!(
        "{helper}\n{}",
        material("r.roughness=xsl_sample_0(i,i.uv0,i.uv0_dx,i.uv0_dy,1u).x;")
    );
    let program = compile(&source, "explicit.wgsl", &Default::default()).unwrap();
    assert_eq!(program.reflection().texture_mask, 1);
    assert_eq!(program.reflection().default_uv_mask, 0);
    assert_eq!(program.emission().unwrap().imports.len(), 1);
    assert!(!program.emission().unwrap().source.contains("unused"));
    compiler::validate(&compiler::parse(&program.emission().unwrap().source).unwrap()).unwrap();
}

#[test]
fn source_name_recognition_is_canonical_and_author_cannot_implement_imports() {
    assert_eq!(
        operation("xsl_sample_0"),
        Some((Slot::BaseColor, NativeWgslTextureOperation::SampleGrad))
    );
    assert_eq!(
        operation("xsl_sample_14"),
        Some((Slot::SheenRoughness, NativeWgslTextureOperation::SampleGrad))
    );
    for name in [
        "xsl_sample_01",
        "xsl_sample_15",
        "xsl_sample_-1",
        "xsl_sample_0_",
    ] {
        assert_eq!(operation(name), None);
    }
    let source = format!("{}\n{}", source(), material("r.roughness=p.roughness;"));
    assert!(compile(&source, "author-import.wgsl", &Default::default()).is_err());
}

#[test]
fn implicit_image_lod_effects_are_reflected_only_when_reachable() {
    use crate::native_wgsl::{
        NativeWgslOptions, NativeWgslResourceBinding as Binding, NativeWgslResourceKind as Kind,
    };
    let options = NativeWgslOptions {
        resources: vec![
            Binding {
                group: 1,
                binding: 2,
                kind: Kind::Texture2dFloat,
            },
            Binding {
                group: 1,
                binding: 3,
                kind: Kind::Sampler,
            },
        ],
        ..Default::default()
    };
    for sample in [
        "textureSample(tex,smp,i.uv0)",
        "textureSampleBias(tex,smp,i.uv0,0.0)",
    ] {
        let source = format!(
            "@group(1) @binding(2) var tex:texture_2d<f32>;@group(1) @binding(3) var smp:sampler;{}",
            material(&format!("r.roughness={sample}.x;"))
        );
        let program = compile(&source, "effect.wgsl", &options).unwrap();
        assert!(program.reflection().has_derivatives);
    }
}
