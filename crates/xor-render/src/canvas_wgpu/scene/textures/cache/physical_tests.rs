//! 完整字节身份与逻辑来源严格准入；不以修订号或CPU指针冒充GPU内容证明。
use super::{test_fixtures as f, *};
use crate::{
    canvas_wgpu::{resource_budget::ResourceBudget, CanvasRenderError},
    production::{
        MaterialTextureEncodingPolicy as Encoding, MaterialTextureResidencyPolicy as Policy,
        RenderAssetSnapshot, RenderTextureAsset,
    },
};

fn plan(
    textures: Vec<RenderTextureAsset>,
    budget: &ResourceBudget,
    policy: Policy,
    encoding: Encoding,
) -> Result<TextureUpdatePlan, CanvasRenderError> {
    super::super::TextureCache::plan(
        None,
        &RenderAssetSnapshot {
            textures,
            ..Default::default()
        },
        &super::super::TextureDeviceProfile::for_test(f::limits(), true),
        16 << 20,
        TexturePlanMode::Normal,
        budget,
        super::super::TexturePolicies {
            residency: policy,
            encoding,
            normal_statistics: false,
        },
    )
}

#[test]
fn physical_sharing_hashes_independent_payloads_and_every_mip_at_same_revision() {
    let first = f::image_extent("a", [4, 4]);
    let mut second = f::image_extent("b", [4, 4]);
    second.revision = 917;
    assert!(!Arc::ptr_eq(&first.mips[0].rgba8, &second.mips[0].rgba8));
    let (budget, _zero) = ResourceBudget::with_initial(352, 0);
    let shared = plan(
        vec![first.clone(), second.clone()],
        &budget,
        Policy::Full,
        Encoding::Rgba8,
    )
    .unwrap();
    assert_eq!(shared.reservation.remaining_bytes(), 352);
    assert_eq!(shared.expected_resource_count, 5);
    assert_eq!(shared.expected_mip_levels, 7);
    assert_eq!(&*shared.physical_graph.logical_root_slots, &[0, 0]);
    assert_eq!(&*shared.physical_graph.root_allocation_ids, &[None, None]);
    drop(shared);
    for mip in [0, 2] {
        let mut changed = second.clone();
        let mut bytes = changed.mips[mip].rgba8.to_vec();
        bytes[0] = 1;
        changed.mips[mip].rgba8 = bytes.into();
        assert!(matches!(
            plan(
                vec![first.clone(), changed],
                &budget,
                Policy::Full,
                Encoding::Rgba8
            ),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 436,
                ..
            })
        ));
        assert_eq!(budget.used_bytes(), 0, "别名失配整批拒绝，不保留先前预留");
    }
}

#[test]
fn physical_sharing_preserves_color_format_and_source_tail_layout() {
    let first = f::image_extent("a", [4, 4]);
    let mut second = f::image_extent("b", [4, 4]);
    second.srgb = false;
    let (budget, _zero) = ResourceBudget::with_initial(1024, 0);
    let distinct = plan(
        vec![first.clone(), second],
        &budget,
        Policy::Full,
        Encoding::Rgba8,
    )
    .unwrap();
    assert_eq!(distinct.reservation.remaining_bytes(), 436);
    assert_eq!(&*distinct.physical_graph.logical_root_slots, &[0, 1]);
    drop(distinct);
    // 两个选中尾实际字节相同，来源尺寸/first不同仍保守隔离采样语义。
    let tail = plan(
        vec![first.clone(), f::image_extent("b", [2, 2])],
        &budget,
        Policy::MaxDimension(2),
        Encoding::Rgba8,
    )
    .unwrap();
    assert_eq!(tail.reservation.remaining_bytes(), 308);
    assert_eq!(&*tail.physical_graph.logical_root_slots, &[0, 1]);
    drop(tail);
    let shared = plan(
        vec![first, f::image_extent("b", [4, 4])],
        &budget,
        Policy::MaxDimension(2),
        Encoding::Rgba8,
    )
    .unwrap();
    assert_eq!(shared.reservation.remaining_bytes(), 288);
    assert_eq!(&*shared.physical_graph.logical_root_slots, &[0, 0]);
}

fn bc7(key: &str, byte: u8) -> RenderTextureAsset {
    let mut image = f::image_extent(key, [8, 8]);
    let mips: Vec<xor_asset::Bc7Mip> = image
        .mips
        .iter()
        .map(|mip| xor_asset::Bc7Mip {
            width: mip.width,
            height: mip.height,
            blocks: vec![byte; (mip.width.div_ceil(4) * mip.height.div_ceil(4) * 16) as usize]
                .into(),
        })
        .collect();
    image.cooked_bc7 = Some(Arc::new(xor_asset::CookedBc7Chain {
        author_mips_digest: xor_asset::author_digest(
            image.srgb,
            image
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap(),
        encoder_profile_fingerprint: [1; 32],
        encoded_payload_digest: xor_asset::encoded_payload_digest(&mips).unwrap(),
        mips,
    }));
    image
}

#[test]
fn physical_sharing_bc7_uses_actual_blocks_and_never_hides_invalid_some() {
    let first = bc7("a", 0);
    let (budget, _zero) = ResourceBudget::with_initial(380, 0);
    let shared = plan(
        vec![first.clone(), bc7("b", 0)],
        &budget,
        Policy::Full,
        Encoding::RequireBc7,
    )
    .unwrap();
    assert_eq!(shared.reservation.remaining_bytes(), 380);
    assert_eq!(&*shared.physical_graph.logical_root_slots, &[0, 0]);
    drop(shared);
    assert!(matches!(
        plan(
            vec![first.clone(), bc7("b", 1)],
            &budget,
            Policy::Full,
            Encoding::RequireBc7
        ),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    let mut invalid = first.clone();
    invalid.key = "b".into();
    let mut encoded = (**invalid.cooked_bc7.as_ref().unwrap()).clone();
    encoded.encoded_payload_digest[0] ^= 1;
    invalid.cooked_bc7 = Some(Arc::new(encoded));
    assert!(matches!(
        plan(vec![first, invalid], &budget, Policy::Full, Encoding::Rgba8),
        Err(CanvasRenderError::InvalidTextureEncoding { .. })
    ));
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn reuse_requires_the_same_immutable_rgba_allocation_at_every_selected_level() {
    use super::physical::MipSources;
    let mut asset = f::image_extent("a", [4, 4]);
    let mut rev = f::full_revision(1, true, [4, 4], 3);
    let full = MipSources::bind(&asset, rev).unwrap();
    assert!(full.matches(&asset.clone(), rev));
    assert_eq!(Arc::strong_count(&asset.mips[1].rgba8), 1);
    let mut independent = asset.clone();
    independent.mips[2].rgba8 = independent.mips[2].rgba8.to_vec().into();
    assert!(!full.matches(&independent, rev));
    drop(independent);
    let tail = Revision {
        first_source_mip: 1,
        extent: [2, 2],
        mip_count: 2,
        ..rev
    };
    let selected = MipSources::bind(&asset, tail).unwrap();
    assert!(!full.matches(&asset, tail));
    Arc::make_mut(&mut asset.mips[0].rgba8)[0] ^= 1;
    assert!(!full.matches(&asset, rev));
    assert!(selected.matches(&asset, tail));
    Arc::make_mut(&mut asset.mips[1].rgba8)[0] ^= 1;
    assert!(!selected.matches(&asset, tail));
    rev.derived_payload_digest = Some([1; 32]);
    assert!(MipSources::bind(&asset, rev).is_none());
}
