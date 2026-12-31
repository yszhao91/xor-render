//! 五槽实际压缩生产消费、负设备、取消与预算纳入同一个GPU合同。
use super::{fixture as f, *};
#[test]
#[ignore = "真实GPU：BC7实际五槽/块mips/288B采样头的前48B/HDR/MaskShadow、独立bcdec、旧owner/取消/无BC设备/低budget"]
fn compressed_texture_bc7_upload_sampling_retirement_and_fallback_are_actual() {
    let context = f::context(true);
    let (scene, source_assets) = data::input();
    let config = f::config(MaterialTextureEncodingPolicy::RequireBc7);
    let options = RuntimeRenderOptions::new(config).unwrap();
    let package = encode_render_asset_package(
        &source_assets,
        &options,
        RenderAssetPackageLimits::default(),
    )
    .unwrap();
    let loaded = decode_render_asset_package(
        package.metadata(),
        package.payload(),
        RenderAssetPackageLimits::default(),
    )
    .unwrap();
    assert_eq!(loaded.options, options);
    let assets = loaded.assets;
    super::super::image::save("e54-native-typed-package", "metadata", package.metadata());
    super::super::image::save("e54-native-typed-package", "payload", package.payload());
    f::json(
        "e54-native-typed-package",
        serde_json::json!({"actual_metadata_sha":package.metadata_sha256(),
        "actual_payload_sha":package.payload_sha256(),"actual_decoded_payload_bytes":loaded.stats.payload_bytes,
        "origin":"official KTX4.4.2 actual native raw/blocks; production codec restored Some before actual GPU upload"}),
    );
    let decoded = reference::decoded(&assets);
    let full_config = ProductionRendererConfig {
        material_texture_residency: MaterialTextureResidencyPolicy::Full,
        ..config
    };
    let mut actual = f::renderer(&context, &scene, &assets, full_config);
    let full = f::draw(&mut actual, &context);
    let (mut reference, full_expected) = reference::image(&context, &scene, &decoded, full_config);
    f::equal("e54-native-bc7-full", &full, &full_expected);
    payload::verify(&actual, &context, &assets, 0, "e54-native-bc7-full-payload");
    let full_owners = owners::Owners::new(&actual, &assets);
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(4))
        .unwrap();
    reference
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(4))
        .unwrap();
    let baseline = f::draw(&mut actual, &context);
    let expected = f::draw(&mut reference, &context);
    full_owners.geometry_same(&actual, &assets);
    full_owners.textures_changed(&actual, &assets);
    lifetime::texture_only(&actual);
    drop(full_owners);
    f::equal("e54-native-bc7-production", &baseline, &expected);
    assert_eq!(
        f::shadow(&actual, &context, "e54-native-bc7-shadow"),
        f::shadow(&reference, &context, "e54-independent-decoder-shadow")
    );
    texel_probe::compare(&actual, &reference, &context);
    payload::verify(&actual, &context, &assets, 1, "e54-native-bc7-payload");
    let owners = owners::Owners::new(&actual, &assets);
    let stable = f::draw(&mut actual, &context);
    owners.geometry_same(&actual, &assets);
    owners.textures_same(&actual, &assets);
    f::equal("e54-native-bc7-stable", &stable, &baseline);
    lifetime::stable(&actual, "e54-native-bc7-stable-uploads");
    drop(reference);
    let restored = transitions::verify(
        &context,
        &scene,
        &assets,
        config,
        &mut actual,
        &baseline,
        owners,
    );
    let accounts = lifetime::Ledgers::new(&actual);
    accounts.save("e54-before-drop-ledgers");
    let last = f::encode(&mut actual, &context, true).unwrap();
    drop(actual);
    accounts.held();
    accounts.save("e54-held-old-command-ledgers");
    f::equal(
        "e54-final-command-after-renderer-drop",
        &last.submit(&context),
        &restored,
    );
    super::super::target_budget::support::wait(context.device());
    accounts.zero();
    accounts.save("e54-final-ledgers");
    budget::verify(&context, &scene, &assets);
    drop(context);
    unsupported::verify(&scene, &assets);
}
mod transitions;
mod unsupported;
