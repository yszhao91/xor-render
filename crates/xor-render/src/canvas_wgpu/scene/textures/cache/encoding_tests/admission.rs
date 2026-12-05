//! 编码与尾选择的合并CPU合同；真实块/采样/退役只由实际GPU合同证明。
use super::*;

pub(super) fn native_snapshot() -> RenderAssetSnapshot {
    let mut texture = test_fixtures::image_extent("encoded", [8, 8]);
    let mips = texture
        .mips
        .iter()
        .map(|mip| xor_asset::Bc7Mip {
            width: mip.width,
            height: mip.height,
            blocks: vec![0; (mip.width.div_ceil(4) * mip.height.div_ceil(4) * 16) as usize].into(),
        })
        .collect::<Vec<_>>();
    let chain = xor_asset::CookedBc7Chain {
        author_mips_digest: xor_asset::author_digest(
            texture.srgb,
            texture
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap(),
        encoder_profile_fingerprint: [1; 32],
        encoded_payload_digest: xor_asset::encoded_payload_digest(&mips).unwrap(),
        mips,
    };
    texture.cooked_bc7 = Some(Arc::new(chain));
    RenderAssetSnapshot {
        textures: vec![texture],
        ..Default::default()
    }
}

#[test]
fn actual_format_tail_block_fee_device_fallback_and_bad_some_admit_atomically() {
    let assets = native_snapshot();
    let profile = TextureDeviceProfile::for_test(limits(), true);
    let (budget, _zero) = ResourceBudget::with_initial(316, 0);
    let policy = TexturePolicies {
        residency: MaterialTextureResidencyPolicy::MaxDimension(4),
        encoding: MaterialTextureEncodingPolicy::RequireBc7,
        normal_statistics: false,
    };
    let plan = TextureCache::plan(
        None,
        &assets,
        &profile,
        256,
        TexturePlanMode::Normal,
        &budget,
        policy,
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 268 + 3 * 16);
    let directory = &plan.residency_directory()[0];
    assert_eq!(
        (
            directory.first_source_mip,
            directory.extent,
            directory.mip_count
        ),
        (1, [4, 4], 3)
    );
    assert_eq!(directory.logical_bytes(), Some(48));
    assert_eq!(
        directory.format,
        MaterialGraphTextureFormat::Bc7RgbaUnormSrgb
    );
    assert_eq!(
        directory.derived_payload_digest,
        Some(
            assets.textures[0]
                .cooked_bc7
                .as_ref()
                .unwrap()
                .encoded_payload_digest
        )
    );
    assert_eq!(plan.sampling_metadata()["encoded"].scale, [1.0; 2]);
    match &plan.actions[0] {
        TextureAction::Upload { mips, .. } => {
            assert_eq!(
                mips.iter()
                    .map(|m| (m.extent, m.logical_bytes, m.padded_bytes))
                    .collect::<Vec<_>>(),
                [([4, 4], 16, 256), ([2, 2], 16, 256), ([1, 1], 16, 256)]
            );
        }
        _ => panic!("合法BC7尾必须真实计划上传"),
    }
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
    let mut obsolete = assets.textures[0].clone();
    obsolete.cooked_bc7 = None;
    let last_source = RenderAssetSnapshot {
        textures: vec![obsolete, assets.textures[0].clone()],
        ..Default::default()
    };
    let final_plan = TextureCache::plan(
        None,
        &last_source,
        &profile,
        256,
        TexturePlanMode::Normal,
        &budget,
        policy,
    )
    .unwrap();
    assert_eq!(
        final_plan.actions.len(),
        1,
        "同key早None不能阻断后最终Require合法BC7"
    );
    assert_eq!(budget.used_bytes(), 316);
    drop(final_plan);
    let mut bad_obsolete = assets.textures[0].clone();
    Arc::make_mut(bad_obsolete.cooked_bc7.as_mut().unwrap()).encoded_payload_digest[0] ^= 1;
    let bad_last_source = RenderAssetSnapshot {
        textures: vec![bad_obsolete, assets.textures[0].clone()],
        ..Default::default()
    };
    assert!(
        matches!(
            TextureCache::plan(
                None,
                &bad_last_source,
                &profile,
                256,
                TexturePlanMode::Normal,
                &budget,
                policy
            ),
            Err(CanvasRenderError::InvalidTextureEncoding { .. })
        ),
        "被覆盖坏Some仍拒绝整批"
    );
    assert_eq!(budget.used_bytes(), 0);
    for encoding in [
        MaterialTextureEncodingPolicy::RequireBc7,
        MaterialTextureEncodingPolicy::PreferBc7,
    ] {
        assert!(matches!(
            TextureCache::plan(
                None,
                &assets,
                &profile,
                128,
                TexturePlanMode::Normal,
                &budget,
                TexturePolicies { encoding, ..policy }
            ),
            Err(CanvasRenderError::InvalidTextureEncoding { .. })
        ));
        assert_eq!(
            budget.used_bytes(),
            0,
            "块行放不下不能checker成功或保留部分预留"
        );
    }
    let unaligned = TexturePolicies {
        residency: MaterialTextureResidencyPolicy::MaxDimension(2),
        ..policy
    };
    assert!(matches!(
        TextureCache::plan(
            None,
            &assets,
            &profile,
            256,
            TexturePlanMode::Normal,
            &budget,
            unaligned
        ),
        Err(CanvasRenderError::InvalidTextureEncoding { .. })
    ));
    let disabled = TextureDeviceProfile::for_test(limits(), false);
    assert!(matches!(
        TextureCache::plan(
            None,
            &assets,
            &disabled,
            256,
            TexturePlanMode::Normal,
            &budget,
            policy
        ),
        Err(CanvasRenderError::InvalidTextureEncoding { .. })
    ));
    let (rgba_budget, _zero) = ResourceBudget::with_initial(352, 0);
    let fallback = TextureCache::plan(
        None,
        &assets,
        &disabled,
        256,
        TexturePlanMode::Normal,
        &rgba_budget,
        TexturePolicies {
            encoding: MaterialTextureEncodingPolicy::PreferBc7,
            ..policy
        },
    )
    .unwrap();
    assert_eq!(
        fallback.encoding_decisions()[0].fallback,
        Some(TextureEncodingFallbackReason::DeviceBcUnavailable)
    );
    assert_eq!(fallback.residency_directory()[0].logical_bytes(), Some(84));
    assert_eq!(fallback.residency_directory()[0].first_source_mip, 1);
    drop(fallback);
    let mut broken = assets.clone();
    Arc::make_mut(broken.textures[0].cooked_bc7.as_mut().unwrap()).encoded_payload_digest[0] ^= 1;
    for encoding in [
        MaterialTextureEncodingPolicy::Rgba8,
        MaterialTextureEncodingPolicy::PreferBc7,
        MaterialTextureEncodingPolicy::RequireBc7,
    ] {
        assert!(matches!(
            TextureCache::plan(
                None,
                &broken,
                &profile,
                256,
                TexturePlanMode::Normal,
                &rgba_budget,
                TexturePolicies { encoding, ..policy }
            ),
            Err(CanvasRenderError::InvalidTextureEncoding { .. })
        ));
    }
    assert_eq!((budget.used_bytes(), rgba_budget.used_bytes()), (0, 0));
}
