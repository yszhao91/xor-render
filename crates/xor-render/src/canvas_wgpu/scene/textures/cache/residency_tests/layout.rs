//! 独立作者尺度、缺层与同账本事务合同；实际Texture/采样由整批GPU专项验证。
use super::super::test_fixtures::{assets, image_extent, limits};
use super::super::*;
use crate::canvas_wgpu::scene::textures::TextureCache;
use crate::{
    canvas_wgpu::{resource_budget::ResourceBudget, CanvasRenderError},
    production::{
        MaterialTextureResidencyPolicy as Policy, RenderAssetSnapshot, RenderTextureAsset,
    },
};

#[test]
fn npot_and_thin_sources_plan_only_the_existing_tail_and_complete_future_scales() {
    let snapshot = RenderAssetSnapshot {
        textures: vec![
            image_extent("npot", [7, 3]),
            image_extent("thin", [1, 9]),
            RenderTextureAsset {
                key: "bad".into(),
                revision: 1,
                srgb: false,
                cooked_bc7: None,
                mip_provenance: None,
                mips: Vec::new(),
            },
        ],
        ..Default::default()
    };
    let (budget, _zero) = ResourceBudget::with_initial(296, 0);
    let plan = TextureCache::plan(
        None,
        &snapshot,
        &crate::canvas_wgpu::scene::textures::TextureDeviceProfile::for_test(limits(), false),
        16 << 20,
        TexturePlanMode::Normal,
        &budget,
        crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(Policy::MaxDimension(3)),
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 268 + 16 + 12);
    assert_eq!(plan.expected_mip_levels, 4 + 2 + 2);
    assert_eq!(plan.sampling_metadata().len(), 2);
    assert_eq!(plan.sampling_metadata()["npot"].scale, [7.0 / 6.0, 1.5]);
    assert_eq!(plan.sampling_metadata()["thin"].scale, [0.25, 9.0 / 8.0]);
    assert_eq!(plan.sampling_metadata()["npot"].source_mips, [7, 3, 3, 1]);
    assert_eq!(plan.sampling_metadata()["thin"].source_mips, [1, 9, 4, 2]);
    assert_eq!(
        std::mem::size_of::<crate::canvas_wgpu::scene::textures::TextureSamplingMetadata>(),
        24
    );
    assert_eq!(plan.rejected, 1);
    let directory = plan.residency_directory();
    assert_eq!(directory.len(), 2, "非法来源不伪造未来图资源");
    assert_eq!(
        (
            &directory[0].key[..],
            directory[0].first_source_mip,
            directory[0].extent,
            directory[0].mip_count,
            directory[0].logical_bytes()
        ),
        ("npot", 1, [3, 1], 2, Some(16)),
    );
    assert_eq!(
        (
            &directory[1].key[..],
            directory[1].first_source_mip,
            directory[1].extent,
            directory[1].mip_count,
            directory[1].logical_bytes()
        ),
        ("thin", 2, [1, 2], 2, Some(12)),
    );
    match &plan.actions[0] {
        TextureAction::Upload {
            revision,
            layout,
            mips,
            ..
        } => {
            assert_eq!(revision.source_extent, [7, 3]);
            assert_eq!(
                (revision.source_mip_count, revision.first_source_mip),
                (3, 1)
            );
            assert_eq!(
                (layout.extent, layout.mip_count, layout.logical_bytes),
                ([3, 1], 2, 16)
            );
            assert_eq!(
                mips.iter()
                    .map(|mip| (mip.extent, mip.logical_bytes))
                    .collect::<Vec<_>>(),
                [([3, 1], 12), ([1, 1], 4)]
            );
        }
        _ => panic!("合法NPOT最终来源必须生成尾上传"),
    }
    assert_eq!(
        snapshot.textures[0].mips[0].width, 7,
        "作者第零层不被物理重编号覆盖"
    );
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn device_cap_selects_existing_tail_but_full_and_missing_authored_mip_reject_atomically() {
    let device = wgpu::Limits {
        max_texture_dimension_2d: 16,
        ..limits()
    };
    let (budget, _zero) = ResourceBudget::with_initial(456, 0);
    let plan = TextureCache::plan(
        None,
        &assets(),
        &crate::canvas_wgpu::scene::textures::TextureDeviceProfile::for_test(device.clone(), false),
        16 << 20,
        TexturePlanMode::Normal,
        &budget,
        crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(Policy::MaxDimension(64)),
    )
    .unwrap();
    assert_eq!(plan.reservation.remaining_bytes(), 268 + 188);
    match &plan.actions[0] {
        TextureAction::Upload {
            revision, layout, ..
        } => {
            assert_eq!(revision.first_source_mip, 2);
            assert_eq!((layout.extent, layout.mip_count), ([9, 4], 4));
        }
        _ => panic!("可行尾层不能先按作者0尺寸丢弃"),
    }
    drop(plan);
    assert!(
        matches!(TextureCache::plan(None, &assets(), &crate::canvas_wgpu::scene::textures::TextureDeviceProfile::for_test(device.clone(), false), 16 << 20,
        TexturePlanMode::Normal, &budget, crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(Policy::Full)),
        Err(CanvasRenderError::InvalidTextureResidency { texture_key, .. }) if texture_key == "paint")
    );
    let mut short = assets();
    short.textures[0].mips.truncate(3);
    assert!(
        matches!(TextureCache::plan(None, &short, &crate::canvas_wgpu::scene::textures::TextureDeviceProfile::for_test(device.clone(), false), 16 << 20,
        TexturePlanMode::Normal, &budget, crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(Policy::MaxDimension(4))),
        Err(CanvasRenderError::InvalidTextureResidency { texture_key, .. }) if texture_key == "paint")
    );
    assert!(matches!(
        TextureCache::plan(
            None,
            &RenderAssetSnapshot::default(),
            &crate::canvas_wgpu::scene::textures::TextureDeviceProfile::for_test(
                device.clone(),
                false
            ),
            16 << 20,
            TexturePlanMode::Normal,
            &budget,
            crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(Policy::MaxDimension(0))
        ),
        Err(CanvasRenderError::InvalidTextureResidency { .. })
    ));
    assert_eq!(
        budget.used_bytes(),
        0,
        "失败不能留下已选其它来源或bank的部分预留"
    );
}
