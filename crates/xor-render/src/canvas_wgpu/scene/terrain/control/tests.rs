//! 纯计划在任何GPU创建前冻结来源/未来Write，显式低容量整体退款。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceBudget;
use std::sync::Arc;
fn request() -> ControlRequest {
    let payload = Arc::new(
        xor_asset::TerrainControlPayload::from_rgba(2, 2, vec![0u8; 16].into(), Default::default())
            .unwrap(),
    );
    let asset =
        crate::production::RenderTerrainControlAsset::from_payload("c".into(), 1, payload.clone())
            .unwrap();
    ControlRequest {
        key: ControlSourceKey::from_asset(&asset),
        source: payload,
        ready: None,
    }
}
#[test]
fn terrain_control_plan_counts_one_actual_source_and_refunds_joint_rejection() {
    let (budget, _) = ResourceBudget::with_initial(16, 0);
    let mut limits = wgpu::Limits {
        max_bindings_per_bind_group: 53,
        ..Default::default()
    };
    let a = request();
    let b = ControlRequest {
        key: a.key.clone(),
        source: a.source.clone(),
        ready: None,
    };
    let plan = ControlPlan::plan(vec![a, b], &budget, &limits).unwrap();
    assert_eq!(budget.used_bytes(), 16);
    assert_eq!(plan.graph().len(), 1);
    let graph = combine(
        Arc::new(crate::production::MaterialGraphLayout::default()),
        plan.graph(),
    );
    assert_eq!(&*graph.texture_root_slots, &[0]);
    assert_eq!(&*graph.texture_upload_roots, &[0]);
    assert_eq!(&*graph.texture_allocation_ids, &[None]);
    assert_eq!(graph.textures[0].mip_count, 1);
    // 两行各256B是实际Copy跨度；原共享staging还预付行尾与起点对齐各255B。
    assert_eq!(plan.staging_bytes(), 512 + 255 + 255);
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
    let (small, _) = ResourceBudget::with_initial(15, 0);
    assert!(ControlPlan::plan(vec![request()], &small, &limits).is_err());
    assert_eq!(small.used_bytes(), 0);
    let mut bad = request();
    bad.key.digest[0] ^= 1;
    assert!(ControlPlan::plan(vec![bad], &budget, &limits).is_err());
    assert_eq!(budget.used_bytes(), 0);
    limits.max_bindings_per_bind_group = 52;
    assert!(ControlPlan::plan(vec![request()], &budget, &limits).is_err());
    assert_eq!(budget.used_bytes(), 0);
}
#[test]
fn terrain_control_graph_preserves_ordinary_physical_alias_and_copy_dependencies() {
    use crate::production::{
        MaterialGraphLayout, MaterialGraphTexture, MaterialGraphTextureFormat,
    };
    let texture = |key: &str| MaterialGraphTexture {
        key: key.into(),
        source_revision: 1,
        extent: [2, 2],
        first_source_mip: 0,
        mip_count: 1,
        format: MaterialGraphTextureFormat::Rgba8Unorm,
        derived_payload_digest: None,
    };
    let base = Arc::new(MaterialGraphLayout {
        textures: vec![texture("a"), texture("z")].into(),
        texture_root_slots: vec![0, 0].into(),
        texture_allocation_ids: vec![None, None].into(),
        texture_upload_roots: vec![0].into(),
        ..Default::default()
    });
    let control = ControlGraphEntry::planned(&request().key);
    let graph = combine(base, std::slice::from_ref(&control));
    let a = graph.textures.iter().position(|t| t.key == "a").unwrap();
    let z = graph.textures.iter().position(|t| t.key == "z").unwrap();
    let c = graph
        .textures
        .iter()
        .position(|t| t.key.contains("terrain_control:"))
        .unwrap();
    assert_eq!(graph.texture_root_slots[z], a as u32);
    assert_eq!(graph.texture_root_slots[c], c as u32);
    assert_eq!(graph.texture_upload_roots.len(), 2);
    assert!(graph.texture_upload_roots.contains(&(a as u32)));
    let removed = combine(graph, &[]);
    assert_eq!(removed.textures.len(), 2);
    assert_eq!(&*removed.texture_root_slots, &[0, 0]);
    assert_eq!(&*removed.texture_upload_roots, &[0]);
}
