//! 独立容量/UV特征值/逐plane游标合同；不以CPU结果声称GPU上传完成。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::textures::{TextureDeviceProfile, TexturePolicies},
};
use crate::production::{
    MaterialTextureResidencyPolicy, RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip,
};

#[test]
fn e83_streaming_cold_tails_joint_capacity_row_limits_and_shared_demand_are_exact() {
    let profile = TextureDeviceProfile::for_test(wgpu::Limits::default(), false);
    let source_assets = super::super::normal_moment_test_assets(1);
    let sources = directory::build(
        &source_assets,
        None,
        &profile,
        65536,
        TexturePolicies {
            residency: MaterialTextureResidencyPolicy::Auto,
            normal_statistics: true,
            ..Default::default()
        },
    )
    .unwrap();
    let source = &sources["revision-image"];
    // 2x2+1x1：RGBA 20B，加两真实half planes各40B，合计100B。
    let tail = &source.tails[1];
    assert_eq!((tail.layout.logical_bytes, tail.total_bytes), (20, 100));
    let (budget, []) = ResourceBudget::with_initial_parts(116, []);
    let mut prior = budget.reserve(16).unwrap();
    let old = prior.lease(16).unwrap();
    drop(prior);
    let candidate = admission::admit("revision-image", source, tail, &budget)
        .unwrap()
        .unwrap();
    assert_eq!(
        candidate
            .leases
            .iter()
            .map(ResourceLease::bytes)
            .sum::<u64>(),
        100
    );
    assert!(
        admission::admit("revision-image", source, tail, &budget)
            .unwrap()
            .is_none()
    );
    drop(candidate);
    let (tight, []) = ResourceBudget::with_initial_parts(115, []);
    let mut reservation = tight.reserve(16).unwrap();
    let held = reservation.lease(16).unwrap();
    assert!(
        admission::admit("revision-image", source, tail, &tight)
            .unwrap()
            .is_none()
    );
    drop((old, held, reservation));
    assert_eq!(budget.used_bytes(), 0);
    assert_eq!(tight.used_bytes(), 0);

    // Copy 512B和整次staging1022B分开；差1B只能容纳一真实块行，不能假完成两行。
    let full = rows::plan(
        "revision-image",
        source,
        tail,
        Cursor::default(),
        512,
        1022,
        65536,
    )
    .unwrap()
    .unwrap();
    assert_eq!((full.padded_bytes, full.staging_bytes), (512, 1022));
    let less = rows::plan(
        "revision-image",
        source,
        tail,
        Cursor::default(),
        512,
        1021,
        65536,
    )
    .unwrap()
    .unwrap();
    assert_eq!((less.padded_bytes, less.next.row), (256, 1));
    assert!(
        rows::plan(
            "revision-image",
            source,
            tail,
            Cursor::default(),
            255,
            1022,
            65536
        )
        .unwrap()
        .is_none()
    );
    let mut cursor = Cursor::default();
    let mut bytes = 0;
    for _ in 0..6 {
        let row = rows::plan("revision-image", source, tail, cursor, 65536, 131072, 65536)
            .unwrap()
            .unwrap();
        bytes += row.source_range.len();
        cursor = row.next;
    }
    assert_eq!(
        (cursor.plane, cursor.mip, cursor.row, bytes),
        (3, 0, 0, 100)
    );

    // sheared source参数空间独立构造，最小texel/world奇异值仍为4。
    let p = [[0., 0., 0.], [1., 0., 0.], [0.5, 1., 0.]];
    let uv = [[0., 0.], [4., 0.], [2., 8.]];
    assert!((demand::metric::triangle_density(p, uv) - 4.).abs() < 1e-12);
    let choices = HashMap::from([(
        "revision-image".into(),
        demand::Demand {
            first: 0,
            pinned: false,
            conservative: false,
        },
    )]);
    let (selected, total, unsatisfied) = selection::select(&sources, &choices, 100);
    assert_eq!(
        (selected["revision-image"].first, total, unsatisfied),
        (1, 100, false)
    );
    assert_eq!(selection::stable_target(Some(0), 2, Some((2, 1)), 3).0, 0);
    assert_eq!(selection::stable_target(Some(0), 2, Some((2, 2)), 3).0, 2);
    assert_eq!(selection::stable_target(Some(2), 0, None, 3).0, 0);

    // 大首行无法装入小暂存块时仍可选合法尾；不把Auto当Full或静默丢完整源。
    let asset = RenderTextureAsset {
        key: "wide".into(),
        revision: 1,
        srgb: false,
        mip_provenance: None,
        cooked_bc7: None,
        mips: (0..8)
            .map(|level| {
                let w = (128_u32 >> level).max(1);
                RenderTextureMip {
                    width: w,
                    height: 1,
                    rgba8: vec![255; (w * 4) as usize].into(),
                }
            })
            .collect(),
    };
    let assets = RenderAssetSnapshot {
        textures: vec![asset],
        ..Default::default()
    };
    let wide = directory::build(
        &assets,
        None,
        &profile,
        256,
        TexturePolicies::rgba8(MaterialTextureResidencyPolicy::Auto),
    )
    .unwrap();
    assert_eq!(wide["wide"].tails[0].revision.first_source_mip, 1);
}
