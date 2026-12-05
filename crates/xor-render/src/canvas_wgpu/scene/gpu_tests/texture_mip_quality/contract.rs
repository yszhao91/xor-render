//! 单一合并合同：真实producer与包恢复后的五槽/Shadow消费者，严格黄金和原账本。
use super::{fixture as f, *};

#[test]
#[ignore = "真实GPU：Cook12/当前包/颜色188数据128/alphaweighted/NPOT/Normal单翻Y五槽、真实mip与Shadow黄金、稳定零资产Copy"]
fn texture_mip_quality_cook_package_and_five_slots_match_independent_goldens() {
    let (scene, assets) = data::scene(producer::cook());
    validate_render_scene_assets(&scene, &assets).unwrap();
    let options = RuntimeRenderOptions::new(data::config()).unwrap();
    let encoded =
        encode_render_asset_package(&assets, &options, RenderAssetPackageLimits::default())
            .unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded = decode_render_asset_package(
        encoded.metadata(),
        encoded.payload(),
        RenderAssetPackageLimits::default(),
    )
    .unwrap();
    assert_eq!(loaded.options, options);
    validate_render_scene_assets(&scene, &loaded.assets).unwrap();
    for (slot, asset) in loaded.assets.textures.iter().enumerate() {
        assert_eq!(
            asset.mip_provenance,
            Some(TextureMipProvenance::v1(golden::recipe(slot)).unwrap())
        );
        let expected = golden::mip_chain(slot);
        assert_eq!(asset.mips.len(), expected.len());
        for (mip, golden) in asset.mips.iter().zip(expected) {
            // RenderTextureMip::Eq比较Arc来源身份；独立黄金必须比较实际字节而非要求共用Arc。
            assert_eq!([mip.width, mip.height], [golden.width, golden.height]);
            assert_eq!(mip.rgba8.as_ref(), golden.rgba8.as_ref());
        }
    }
    super::super::image::save("e55-runtime-package", "metadata", encoded.metadata());
    super::super::image::save("e55-runtime-package", "payload", encoded.payload());
    f::json(
        "e55-runtime-package",
        serde_json::json!({"version":loaded.package_version,
        "actual_metadata_sha256":encoded.metadata_sha256(),"actual_payload_sha256":encoded.payload_sha256(),
        "actual_metadata_bytes":loaded.stats.metadata_bytes,"actual_payload_bytes":loaded.stats.payload_bytes,
        "actual_options":format!("{:?}",loaded.options),"expected_source":"handwritten golden source and mip rows"}),
    );
    let (_, reference_assets) = data::scene((0..5).map(golden::asset).collect());
    let context = super::super::data_layers::fixture::context(false);
    eprintln!(
        "E55 actual adapter={:?} features={:?} limits={:?}",
        context.adapter().get_info(),
        context.device().features(),
        context.device().limits()
    );
    let mut actual = f::renderer(&context, &scene, &loaded.assets, loaded.options);
    let mut reference = f::renderer(&context, &scene, &reference_assets, options);
    assert!(actual.scene.pipelines.storage_instances);
    let full = f::draw(&mut actual, &context, &scene);
    let expected_full = f::draw(&mut reference, &context, &scene);
    f::equal("e55-full-golden", &full, &expected_full);
    observation::verify(&actual, &context, [0; 5], "e55-full");
    texel_probe::compare(&actual, &reference, &context, "e55-full-bg-texels");
    assert!(actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(1))
        .unwrap());
    // 独立手写作者黄金预先裁尾，再走原Full上传；不复用被测Tail计划选first。
    let reference_tail = data::author_tail(&reference_assets);
    reference.set_assets(&reference_tail);
    let tail = f::draw(&mut actual, &context, &scene);
    let expected_tail = f::draw(&mut reference, &context, &scene);
    f::equal("e55-tail-golden", &tail, &expected_tail);
    assert_ne!(
        tail.hdr, full.hdr,
        "weighted色与实际新mip必须改变真实HDR，不能只保存未用资产"
    );
    observation::verify(&actual, &context, [1, 1, 2, 1, 1], "e55-tail");
    observation::reference_tail(&reference, &context);
    texel_probe::compare(&actual, &reference, &context, "e55-tail-bg-texels");
    assert_eq!(
        f::shadow(&actual, &context, "e55-actual-mask-shadow"),
        f::shadow(&reference, &context, "e55-golden-mask-shadow"),
        "实际MaskShadow采样Cook产物，与手写RGBA黄金depth严格一致"
    );
    let stable = f::draw(&mut actual, &context, &scene);
    f::equal("e55-stable-golden", &stable, &expected_tail);
    observation::stable(&actual, "e55-stable-zero-asset-copy");
    let typed_tail = data::author_tail(&loaded.assets);
    admission::reject_future_data_colors(&reference, &context, &scene, &typed_tail);
    let actual_accounts = ledgers::Ledgers::new(&actual);
    let reference_accounts = ledgers::Ledgers::new(&reference);
    actual_accounts.save("e55-actual-before-drop-ledgers");
    reference_accounts.save("e55-golden-before-drop-ledgers");
    drop((actual, reference));
    super::super::target_budget::support::wait(context.device());
    actual_accounts.zero();
    reference_accounts.zero();
    actual_accounts.save("e55-actual-final-ledgers");
    reference_accounts.save("e55-golden-final-ledgers");
}
