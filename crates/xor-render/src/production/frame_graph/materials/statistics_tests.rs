//! 两RGBA16F真实尾及消费者域；没有GPU性能/物理VRAM结论。
use super::*;
use crate::{AccessMode, RenderGraph};
use std::sync::Arc;
#[test]
fn normal_moment_pair_graph_has_exact_cost_and_hdr_reads_without_shadow_or_m1() {
    let author = MaterialGraphTexture {
        key: "normal".into(),
        source_revision: 7,
        first_source_mip: 1,
        extent: [2, 2],
        mip_count: 2,
        format: MaterialGraphTextureFormat::Rgba8Unorm,
        derived_payload_digest: None,
    };
    let statistics = MaterialGraphNormalMoment {
        texture_key: "normal".into(),
        texture_revision: 7,
        first_source_mip: 1,
        extent: [2, 2],
        mip_count: 2,
        moments_digest: [3; 32],
    };
    let mut row = [0u32; 72];
    row[..10].fill(1f32.to_bits());
    row[10] = 3;
    for slot in 0..5 {
        row[12 + slot * 8] = 1f32.to_bits();
        row[17 + slot * 8] = 1f32.to_bits();
        row[52 + slot * 4..56 + slot * 4].copy_from_slice(&[1, 1, 1, 0]);
    }
    // 实际法线为4×4作者链的首层1驻留尾；其它四槽绑定真实1×1 fallback。
    row[56..60].copy_from_slice(&[4, 4, 3, 1]);
    let layout = MaterialGraphLayout {
        textures: Arc::from([author]),
        normal_statistics: Arc::from([statistics]),
        normal_statistics_bank: true,
        fallback_bank: true,
        sampling: Arc::from([row]),
        ..Default::default()
    };
    validate(&layout).unwrap();
    let mut graph = RenderGraph::new();
    let reads = imports::import(&mut graph, &layout);
    let pairs = graph
        .resources()
        .filter(|r| r.name.starts_with("normal_moment_"))
        .collect::<Vec<_>>();
    assert_eq!(pairs.len(), 4);
    assert_eq!(pairs.iter().map(|r| r.size.unwrap()).sum::<u64>(), 96);
    for resource in pairs {
        assert!(resource.name.contains("Rgba16Float"));
        assert!(reads.hdr.contains(&(resource.id, AccessMode::Read)));
        assert!(!reads.shadow_mask.contains(&(resource.id, AccessMode::Read)));
    }
    let mut bad = layout.clone();
    let mut stats = bad.normal_statistics.to_vec();
    stats[0].first_source_mip = 0;
    bad.normal_statistics = stats.into();
    assert!(validate(&bad).is_err());
    let mut bad = layout.clone();
    bad.normal_statistics_bank = false;
    assert!(validate(&bad).is_err());
    let mut bad = layout.clone();
    row[10] = 7;
    bad.sampling = Arc::from([row]);
    assert!(validate(&bad).is_err(), "正负半球不能同时设置");
}
