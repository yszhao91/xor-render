//! 当前包保旧Native4；可选Mask5沿原Native标签离源编译，不反序列化可信IR。
use super::*;
use xor_asset::CompiledMaterialProgram;
fn native(source: &str) -> Arc<CompiledMaterialProgram> {
    Arc::new(CompiledMaterialProgram::Wgsl(
        xor_xsl::native_wgsl::compile(source, "package-mask.wgsl", &Default::default()).unwrap(),
    ))
}
fn programs() -> [Arc<CompiledMaterialProgram>; 2] {
    let plain = "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var r=XorSurface();r.roughness=p.roughness;r.connected=4u;return r;}";
    [
        native(plain),
        native(&format!(
            "{plain}\nfn material_mask(uv:vec2<f32>)->f32{{return step(0.5,uv.x);}}"
        )),
    ]
}
#[test]
fn original39_source_free_native_masks_preserve_base_override_and_inheritance() {
    let [plain, masked] = programs();
    let assets = RenderAssetSnapshot {
        materials: vec![
            material_program::base("plain", plain.clone()),
            material_program::base("masked", masked.clone()),
        ],
        material_instances: vec![
            RenderMaterialInstanceAsset {
                key: "inherit".into(),
                revision: 1,
                label: "继承".into(),
                parent: "masked".into(),
                overrides: Default::default(),
            },
            RenderMaterialInstanceAsset {
                key: "override".into(),
                revision: 1,
                label: "替换".into(),
                parent: "plain".into(),
                overrides: RenderMaterialOverrides {
                    program: Some(MaterialProgramOverride::Program(masked.clone())),
                    ..Default::default()
                },
            },
            RenderMaterialInstanceAsset {
                key: "disable".into(),
                revision: 1,
                label: "停用".into(),
                parent: "masked".into(),
                overrides: RenderMaterialOverrides {
                    program: Some(MaterialProgramOverride::Disabled),
                    ..Default::default()
                },
            },
        ],
        ..Default::default()
    };
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &Default::default(), limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let expected = masked.digest();
    drop(assets);
    drop(plain);
    drop(masked);
    let cold = decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    let library = CompiledMaterialLibrary::compile(&cold.assets);
    assert!(library.issues().is_empty(), "{:?}", library.issues());
    for key in ["masked", "inherit", "override"] {
        let program = library.get(key).unwrap().program.as_ref().unwrap();
        assert_eq!(program.digest(), expected);
        assert!(program.as_wgsl().unwrap().mask().is_some());
    }
    assert!(
        library
            .get("plain")
            .unwrap()
            .program
            .as_ref()
            .unwrap()
            .as_wgsl()
            .unwrap()
            .mask()
            .is_none()
    );
    assert!(library.get("disable").unwrap().program.is_none());
    let again = encode_render_asset_package(&cold.assets, &cold.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
}
#[test]
fn package_rejects_mask_abi_downgrade_and_maskless_false_upgrade() {
    for program in programs() {
        let masked = program.as_wgsl().unwrap().mask().is_some();
        let assets = RenderAssetSnapshot {
            materials: vec![material_program::base("native", program)],
            ..Default::default()
        };
        let limits = RenderAssetPackageLimits::default();
        let encoded = encode_render_asset_package(&assets, &Default::default(), limits).unwrap();
        let mut altered = encoded.metadata().to_vec();
        let abi = if masked {
            b"xor-native-surface/5"
        } else {
            b"xor-native-surface/4"
        };
        let offset = altered.windows(abi.len()).position(|v| v == abi).unwrap();
        altered[offset + abi.len() - 1] = if masked { b'4' } else { b'5' };
        let error = decode_render_asset_package(&altered, encoded.payload(), limits)
            .unwrap_err()
            .to_string();
        assert!(error.contains("Mask根不一致"), "{error}");
    }
}
