//! 新morph银行冷重开、共享身份、原包版本与联合额度一次验收。
use super::*;
use xor_asset::{
    ModelAnimationChannel, ModelAnimationClip, ModelAnimationInterpolation, ModelAnimationSampler,
    ModelAnimationTarget, ModelAnimationValues, ModelMorphTarget,
};

fn package() -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let (mut assets, options) = animation_fixture::package();
    let animation = Arc::make_mut(assets.meshes[0].animation.as_mut().unwrap());
    let source = Arc::make_mut(&mut animation.source);
    source.nodes[1].morph_weights = (0..52).map(|i| (i as f32 - 26.) / 8.).collect();
    source.clips.push(ModelAnimationClip {
        source_index: 52,
        name: "原target序号与有限负权重".into(),
        samplers: vec![ModelAnimationSampler {
            source_index: 99,
            interpolation: ModelAnimationInterpolation::Linear,
            times: vec![0., 1.],
            values: ModelAnimationValues::Scalars(
                (0..104).map(|i| (i as f32 - 52.) / 16.).collect(),
            ),
        }],
        channels: vec![ModelAnimationChannel {
            node: 1,
            sampler: 0,
            target: ModelAnimationTarget::Weights,
        }],
    });
    animation.primitives[0].morph_targets = (0..52)
        .map(|i| ModelMorphTarget {
            positions: vec![[i as f32 / 64., -0.0, 0.125]; 3],
            normals: vec![[0., 0.01, -0.0]; 3],
            tangents: Vec::new(),
        })
        .collect();
    assets.meshes[1].animation = assets.meshes[0].animation.clone();
    (assets, options)
}

#[test]
fn e86_morph_runtime_v21_cold_52_targets_alias_scalar_bits_and_v20_option() {
    let (assets, options) = package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(loaded.stats.animation_bank_count, 1);
    for magic in [b"XORANM02", b"XORDYN02", b"XORMOR01"] {
        assert!(encoded.payload().windows(8).any(|v| v == magic));
    }
    assert_eq!(
        loaded.assets.meshes[0].animation,
        assets.meshes[0].animation
    );
    assert!(Arc::ptr_eq(
        loaded.assets.meshes[0].animation.as_ref().unwrap(),
        loaded.assets.meshes[1].animation.as_ref().unwrap(),
    ));
    let again =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());

    // 原无morph图不升级银行；遮挡配置独立选择V20并冷保留。
    let (legacy, options) = animation_fixture::package();
    let old = encode_render_asset_package(&legacy, &options, Default::default()).unwrap();
    assert_eq!(&old.payload()[..8], b"XORANM01");
    assert!(old.payload().windows(8).any(|v| v == b"XORDYN01"));
    assert_eq!(
        u32::from_le_bytes(old.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let mut config = options.renderer_config();
    config.gpu_occlusion_culling = true;
    let options = RuntimeRenderOptions::new(config).unwrap();
    let encoded = encode_render_asset_package(&legacy, &options, Default::default()).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert!(loaded.options.renderer_config().gpu_occlusion_culling);
    assert_eq!(encoded.payload(), old.payload());
}

#[test]
fn e86_morph_runtime_rejects_version_joint_quota_and_node_target_mismatch() {
    let (assets, options) = package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let low = RenderAssetPackageLimits {
        max_decoded_payload_bytes: encoded.stats().decoded_unique_payload_bytes - 1,
        ..Default::default()
    };
    assert!(encode_render_asset_package(&assets, &options, low).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), low).is_err());
    // V20和V21的metadata尾相同；单改版本须在typed银行建立之前拒绝。
    let mut metadata = encoded.metadata().to_vec();
    metadata[8..12].copy_from_slice(&20u32.to_le_bytes());
    assert!(decode_render_asset_package(&metadata, encoded.payload(), Default::default()).is_err());
    let mut mismatch = assets.clone();
    Arc::make_mut(&mut Arc::make_mut(mismatch.meshes[0].animation.as_mut().unwrap()).source).nodes
        [1]
    .morph_weights
    .pop();
    assert!(encode_render_asset_package(&mismatch, &options, Default::default()).is_err());
    let mut nonfinite = assets;
    Arc::make_mut(nonfinite.meshes[0].animation.as_mut().unwrap()).primitives[0].morph_targets
        [51]
    .positions[2][1] = f32::NAN;
    assert!(encode_render_asset_package(&nonfinite, &options, Default::default()).is_err());
}
