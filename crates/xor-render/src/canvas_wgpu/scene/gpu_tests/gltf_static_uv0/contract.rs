//! 一个两route实际生产合同；所有GPU expected源于冻结作者黄金，不以CPU模拟替代。
use super::{fixture as f, *};
#[test]
#[ignore = "真实GPU：glTF StaticUv0 Cook/proof/typed/当前包，Storage与Attributes五槽/MaskShadow/Material64/48B和signed normal方向"]
fn gltf_static_uv0_cooked_package_reaches_actual_gpu_consumers() {
    let model = producer::cook();
    let scene = data::scene();
    let assets = data::assets(&model);
    let options = data::options();
    validate_render_scene_assets(&scene, &assets).unwrap();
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
    super::super::image::save("e56-package", "metadata", encoded.metadata());
    super::super::image::save("e56-package", "payload", encoded.payload());
    f::json(
        "e56-package",
        serde_json::json!({"metadata_sha256":encoded.metadata_sha256(),"payload_sha256":encoded.payload_sha256(),
        "actual_stats":{"texture_count":loaded.stats.texture_count,"mesh_count":loaded.stats.mesh_count,
            "material_count":loaded.stats.material_count,"metadata_bytes":loaded.stats.metadata_bytes,
            "payload_bytes":loaded.stats.payload_bytes,"decoded_unique_payload_bytes":loaded.stats.decoded_unique_payload_bytes},
        "source":"real GLB importer/Cook/typed model mapped to current package","reference":"handwritten immutable mesh and RGBA mips"}),
    );
    let golden = golden::assets();
    validate_render_scene_assets(&scene, &golden).unwrap();
    for attributes in [false, true] {
        let context = super::super::data_layers::fixture::context(attributes);
        let route = if attributes { "attributes" } else { "storage" };
        let mut actual = f::renderer(&context, &scene, &loaded.assets, loaded.options);
        let mut reference = f::renderer(&context, &scene, &golden, options);
        assert_eq!(actual.scene.pipelines.storage_instances, !attributes);
        let a = f::draw(&mut actual, &context, &scene);
        let b = f::draw(&mut reference, &context, &scene);
        f::equal(&format!("e56-{route}-full"), &a, &b);
        assert_eq!(
            f::shadow(
                &actual,
                &context,
                &format!("e56-{route}-actual-mask-shadow")
            ),
            f::shadow(
                &reference,
                &context,
                &format!("e56-{route}-golden-mask-shadow")
            )
        );
        observation::verify(&actual, &context, &format!("e56-{route}"));
        direction::verify(&actual, &context, &format!("e56-{route}-normal-directions"));
        let stable = f::draw(&mut actual, &context, &scene);
        f::equal(&format!("e56-{route}-stable"), &stable, &b);
        observation::stable(&actual, &format!("e56-{route}-stable-copy"));
        let actual_accounts = ledgers::Ledgers::new(&actual);
        let reference_accounts = ledgers::Ledgers::new(&reference);
        actual_accounts.save(&format!("e56-{route}-actual-before-drop"));
        reference_accounts.save(&format!("e56-{route}-golden-before-drop"));
        drop((actual, reference));
        super::super::target_budget::support::wait(context.device());
        actual_accounts.zero();
        reference_accounts.zero();
        actual_accounts.save(&format!("e56-{route}-actual-final"));
        reference_accounts.save(&format!("e56-{route}-golden-final"));
    }
}
