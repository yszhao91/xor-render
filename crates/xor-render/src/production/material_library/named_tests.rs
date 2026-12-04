//! 不重复实现Set/Reset；通过真实材质父链验证程序选择和唯一bindings Owner。
use super::*;
use crate::production::*;
use std::sync::Arc;
use xor_xsl::{
    MaterialParameterDeclaration as Declaration, MaterialParameterInterface as Interface,
    MaterialParameterOverride as Op, MaterialParameterOverrides as Overrides,
    MaterialParameterValue as Value,
};

fn program() -> Arc<xor_asset::CompiledMaterialProgram> {
    let declaration = Declaration::new("gain".into(), Value::F32(0.4)).unwrap();
    let symbol = declaration.native_symbol();
    let interface = Interface::new(vec![declaration]).unwrap();
    let source = format!(
        "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();r.roughness={symbol}(p);r.connected=4u;return r;}}"
    );
    xor_asset::compile_material_program(
        &xor_asset::MaterialProgramArtifact::Wgsl {
            abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
            source: Arc::from(source),
            interface: Arc::new(interface),
        },
        "named-parent.wgsl",
    )
    .unwrap()
}
fn set(value: f32) -> Overrides {
    Overrides::new(vec![Op::Set {
        name: "gain".into(),
        value: Value::F32(value),
    }])
    .unwrap()
}
fn assets() -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        materials: vec![RenderMaterialAsset {
            key: "base".into(),
            revision: 1,
            label: "base".into(),
            surface: Default::default(),
            textures: Default::default(),
            program: Some(xor_asset::ReadyMaterialProgram::from_surface(program())),
            named_parameters: set(0.2),
        }],
        material_instances: vec![
            RenderMaterialInstanceAsset {
                key: "child".into(),
                revision: 1,
                label: "child".into(),
                parent: "base".into(),
                overrides: RenderMaterialOverrides {
                    named_parameters: set(0.8),
                    ..Default::default()
                },
            },
            RenderMaterialInstanceAsset {
                key: "reset".into(),
                revision: 1,
                label: "reset".into(),
                parent: "child".into(),
                overrides: RenderMaterialOverrides {
                    named_parameters: Overrides::new(vec![Op::Reset {
                        name: "gain".into(),
                    }])
                    .unwrap(),
                    ..Default::default()
                },
            },
        ],
        ..Default::default()
    }
}
#[test]
fn explicit_named_set_inherits_and_reset_returns_program_default_without_new_program() {
    let source = assets();
    let library = CompiledMaterialLibrary::compile(&source);
    assert!(library.issues().is_empty(), "{:?}", library.issues());
    for (key, expected) in [("base", 0.2f32), ("child", 0.8), ("reset", 0.4)] {
        let material = library.get(key).unwrap();
        assert_eq!(
            material.named_parameters.cells(),
            &[[expected.to_bits(), 0, 0, 0]]
        );
        assert!(Arc::ptr_eq(
            material.program.as_ref().unwrap(),
            source.materials[0].surface_program().unwrap()
        ));
    }
}
#[test]
fn unknown_named_override_is_rejected_and_plain_default_needs_no_named_allocation() {
    let mut source = assets();
    source.material_instances[0].overrides.named_parameters = Overrides::new(vec![Op::Set {
        name: "unknown".into(),
        value: Value::U32(1),
    }])
    .unwrap();
    let library = CompiledMaterialLibrary::compile(&source);
    assert!(library.get("child").is_none());
    assert!(!library.issues().is_empty());
    let plain = ResolvedRenderMaterial::inline("plain", Default::default());
    assert!(plain.named_parameters.cells().is_empty());
    assert_eq!(plain.named_parameters.logical_bytes(), 0);
}
#[test]
fn v35_roundtrip_keeps_typed_overrides_and_named_artifact_then_rejects_all_prior_versions() {
    let source = assets();
    let limits = RenderAssetPackageLimits::default();
    let package = encode_render_asset_package(&source, &Default::default(), limits).unwrap();
    let restored =
        decode_render_asset_package(package.metadata(), package.payload(), limits).unwrap();
    assert_eq!(restored.assets.materials, source.materials);
    assert_eq!(
        restored.assets.material_instances,
        source.material_instances
    );
    assert_eq!(restored.stats, package.stats().clone());
    for version in 0u32..35 {
        let mut metadata = package.metadata().to_vec();
        metadata[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(
            matches!(decode_render_asset_package(&metadata,package.payload(),limits),Err(RenderAssetPackageError::UnsupportedVersion(v)) if v==version)
        );
    }
}
