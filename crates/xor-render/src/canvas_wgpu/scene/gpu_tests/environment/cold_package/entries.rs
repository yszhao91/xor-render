//! 一项综合证明当前包环境原数据、HDR幅值、严格同源图片与稳态零重传。
use super::*;

#[test]
#[ignore = "真实GPU：Root合批一次验证离源HDR，不重跑旧环境积分或性能套件"]
fn e74_cold_hdr_package_reaches_original_ibl_and_preserves_warm_allocations() {
    let context = super::super::super::shared_surface::fixture::context(false);
    let asset = fixtures::hdr_file();
    let (mut scene, assets) = fixtures::scene(&asset);
    scene.environment.intensity = 1.75;
    scene.environment.rotation_xyzw = [0., 0.5_f32.sqrt(), 0., 0.5_f32.sqrt()];
    validate_render_scene_assets(&scene, &assets).unwrap();
    let options = RuntimeRenderOptions::new(support::config()).unwrap();
    budget::reject_zero(&context, &scene, &assets, &options);
    let encoded =
        encode_render_asset_package(&assets, &options, RenderAssetPackageLimits::default())
            .unwrap();
    let save = |label: &str, extension: &str, bytes: &[u8]| {
        super::super::super::image::save(label, extension, bytes)
    };
    save("e74-hdr-package", "meta", encoded.metadata());
    save("e74-hdr-package", "bin", encoded.payload());
    assert_eq!(
        &encoded.metadata()[8..12],
        &crate::production::RENDER_ASSET_PACKAGE_VERSION.to_le_bytes()
    );
    let loaded = decode_render_asset_package(
        encoded.metadata(),
        encoded.payload(),
        RenderAssetPackageLimits::default(),
    )
    .unwrap();
    validate_render_scene_assets(&scene, &loaded.assets).unwrap();
    assert_eq!(loaded.options, options);
    let recovered = &loaded.assets.environments[0];
    assert_eq!(recovered.asset_key(), asset.asset_key());
    assert_eq!(recovered.revision(), asset.revision());
    assert_eq!(recovered.content_id(), asset.content_id());
    assert_eq!(recovered.metadata(), asset.metadata());
    assert_eq!(recovered.rgba16f_le(), asset.rgba16f_le());
    assert_eq!(recovered.quantization(), asset.quantization());
    assert_eq!(recovered.rgba32f().len(), asset.rgba32f().len());
    for (a, b) in recovered.rgba32f().iter().zip(asset.rgba32f()) {
        assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits));
    }
    let mut actual = io::renderer(&context, &scene, &loaded.assets, &loaded.options);
    let first = io::draw(&mut actual, &context, "e74-cold-hdr-first");
    let diagnostics = actual.diagnostics();
    assert_eq!(
        diagnostics.environment.actual_mode,
        crate::canvas_scene::EnvironmentMode::HdrIbl
    );
    assert!(diagnostics.environment.cook_required);
    assert!(diagnostics.environment.source_uploaded_bytes > 0);
    let outputs = actual.scene.environment.test_outputs().unwrap();
    let source = capture::read(
        outputs.panorama.as_ref().unwrap(),
        0,
        0,
        context.device(),
        context.queue(),
        "e74-cold-hdr-actual-panorama",
    );
    let pixels = capture::decode(asset.rgba16f_le());
    assert_eq!(
        (source.width, source.height),
        (asset.width(), asset.height())
    );
    assert_eq!(
        source.pixels, pixels,
        "真实上传必须严格等于原规范源half，不截到SDR"
    );
    assert!(source
        .pixels
        .iter()
        .any(|pixel| pixel[..3].iter().any(|v| *v >= 1024.)));
    assert!(capture::decode(&first.hdr)
        .iter()
        .any(|pixel| pixel[0] > 0.));
    let mut reference = io::renderer(&context, &scene, &assets, &options);
    let expected = io::draw(&mut reference, &context, "e74-author-hdr-reference");
    assert_eq!(first, expected, "冷包与同源作者实际图/HDR严格相等");
    // 真提交/完成后生产状态自己退休scratch；不人工置Ready或复写账本。
    drop(outputs);
    let warm = io::draw(&mut actual, &context, "e74-cold-hdr-warm");
    assert_eq!(first, warm);
    let d = actual.diagnostics();
    assert!(d.environment.ready);
    assert!(!d.environment.cook_required);
    assert!(!d.environment.dfg_cook_required);
    assert_eq!(d.environment.source_uploaded_bytes, 0);
    assert_eq!(d.environment.params_uploaded_bytes, 0);
    assert_eq!(d.environment.bindings_created, 0);
    let stable = state::Frozen::new(&actual);
    // 再次仅冷decode并install同一身份，不凭Arc地址变化重复生成环境。
    actual.replace_assets(loaded.assets.as_ref().clone());
    let repeated = io::draw(&mut actual, &context, "e74-cold-hdr-same-install");
    assert_eq!(warm, repeated);
    stable.assert_unchanged(&actual);
    assert_eq!(actual.diagnostics().environment.source_uploaded_bytes, 0);
    assert!(!actual.diagnostics().environment.cook_required);
    drop(stable);
    let budget = actual.scene.environment.test_budget();
    drop(actual);
    drop(reference);
    support::frame::wait(context.device());
    assert_eq!(budget.used_bytes(), 0);
    save(
        "e74-cold-hdr-scope",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "package_version":loaded.package_version,"source_size":[asset.width(),asset.height()],
            "source_peak":pixels.iter().flat_map(|p| p[..3].iter().copied()).fold(0.,f64::max),
            "same_source_rgba_hdr_strict":true,"warm_source_upload_bytes":0,
            "warm_cook":false,"final_environment_ledger":0,
            "quality":"未作新积分/通用品质验收","performance":"未测FPS/VRAM或建筑规模"
        }))
        .unwrap(),
    );
}
