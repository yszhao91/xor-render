//! 验证实际生产图而非复制Shader；CPU合同不冒充GPU输出验收。
use super::*;
use crate::production::frame_graph::{
    self as fg, assembly, EnvironmentGraphState as E, MeshLodGraphState as L,
    OcclusionGraphState as O, ProductionPass as P,
};
use crate::{AccessMode as A, RenderGraph, ResourceId};
use std::sync::Arc;

fn layout(fresh: bool) -> MaterialGraphLayout {
    let texture = |key: &str| MaterialGraphTexture {
        key: key.into(),
        source_revision: if key == "a" { 1 } else { 9 },
        first_source_mip: 0,
        extent: [4, 4],
        mip_count: 3,
        format: MaterialGraphTextureFormat::Rgba8UnormSrgb,
        derived_payload_digest: None,
    };
    let mut row = [0; 72];
    row[..10].fill(1f32.to_bits());
    for slot in 0..5 {
        row[12 + slot * 8] = 1f32.to_bits();
        row[17 + slot * 8] = 1f32.to_bits();
        row[52+slot*4..56+slot*4].copy_from_slice(&[4,4,3,0]);
    }
    MaterialGraphLayout {
        textures: Arc::from([texture("a"), texture("b")]),
        texture_root_slots: Arc::from([0, 0]),
        texture_allocation_ids: Arc::from([(!fresh).then_some(7); 2]),
        texture_upload_roots: if fresh { Arc::from([0]) } else { Arc::from([]) },
        sampling: Arc::from([row]),
        mask_sources: Arc::from([Some("b".into())]),
        fallback_bank: true,
        ..Default::default()
    }
}
fn graph(layout: &MaterialGraphLayout) -> (RenderGraph, Vec<(crate::PassId, P)>) {
    assembly::build_with_material_resources(
        fg::ProductionRendererConfig {
            gpu_visibility: false,
            gpu_local_lights: false,
            ..Default::default()
        },
        E::Fallback,
        None,
        O::Disabled,
        L::Disabled,
        &[],
        &[],
        layout,
    )
}
fn root(graph: &RenderGraph) -> ResourceId {
    let textures = graph
        .resources()
        .filter(|r| r.name.starts_with("material_texture_"))
        .collect::<Vec<_>>();
    assert_eq!(textures.len(), 1, "两个逻辑键是同一个物理资源");
    textures[0].id
}
fn reads(graph: &RenderGraph, name: &str, id: ResourceId) {
    assert!(graph
        .passes()
        .find(|p| p.name == name)
        .unwrap()
        .inputs
        .contains(&(id, A::Read)));
}
fn local() -> fg::LocalShadowGraphLayout {
    fg::LocalShadowGraphLayout::new(
        fg::LocalShadowGraphTexture {
            allocation_id: 1,
            logical_bytes: 128 * 128 * 4,
            resolution: 128,
            layers: 1,
        },
        fg::LocalShadowGraphBuffer {
            allocation_id: 2,
            logical_bytes: 3344 * 16,
            stride: 3344,
        },
        fg::LocalShadowGraphBuffer {
            allocation_id: 3,
            logical_bytes: 80,
            stride: 80,
        },
        vec![fg::LocalShadowGraphView {
            output_slot: 0,
            dynamic_offset: 0,
            family_count: 1,
        }],
        vec![],
    )
    .unwrap()
}
#[test]
fn physical_alias_full_copy_initializes_main_and_both_shadow_readers() {
    let layout = layout(true);
    validate(&layout).unwrap();
    let (g, m) = graph(&layout);
    let (mut g, _) =
        fg::local_shadows::extend_for_texture_streaming(g, m, &local(), &layout).unwrap();
    let id = root(&g);
    for name in ["HdrForward", "ShadowMap", "LocalShadowMap"] {
        reads(&g, name, id);
    }
    let upload = g.passes().find(|p| p.name == "SceneUpload").unwrap().id;
    assert!(g
        .get_pass(upload)
        .unwrap()
        .outputs
        .contains(&(id, A::Write)));
    let order = g.topological_sort().unwrap();
    let at = |name| {
        order
            .iter()
            .position(|id| g.get_pass(*id).unwrap().name == name)
            .unwrap()
    };
    assert!(at("SceneUpload") < at("ShadowMap") && at("SceneUpload") < at("LocalShadowMap"));
    assert!(at("SceneUpload") < at("HdrForward"));
    assert!(g.remove_pass(upload));
    assert!(
        g.topological_sort().is_err(),
        "缺实际根Copy不能把新纹理冒充persistent已初始化"
    );
}
#[test]
fn cancelled_full_copy_replay_writes_the_ready_alias_root_and_preserves_orphan_target() {
    let layout = layout(false);
    let (g, m) = graph(&layout);
    let (g, m) = fg::local_shadows::extend_for_texture_streaming(g, m, &local(), &layout).unwrap();
    let t = |id| fg::TextureStreamingGraphTexture {
        allocation_id: id,
        logical_bytes: 84,
        extent: [4, 4],
        mip_count: 3,
        format: MaterialGraphTextureFormat::Rgba8UnormSrgb,
    };
    let writes = fg::TextureStreamingGraphLayout::new(vec![t(7), t(99)]).unwrap();
    let (g, _) = fg::texture_streaming::extend_for_occlusion_query(g, m, &writes, &layout).unwrap();
    let id = root(&g);
    let upload = g.passes().find(|p| p.name == "SceneUpload").unwrap();
    assert_eq!(
        upload.outputs.len(),
        2,
        "取消旧根仍Copy；不能误接到当前新根"
    );
    assert!(upload.outputs.contains(&(id, A::Write)));
    for name in ["HdrForward", "ShadowMap", "LocalShadowMap"] {
        reads(&g, name, id);
    }
    let orphan = g
        .resources()
        .find(|r| r.name.contains("candidate_allocation_99_"))
        .unwrap();
    assert!(g
        .passes()
        .all(|p| !p.inputs.iter().any(|(r, _)| *r == orphan.id)));
    assert!(g.topological_sort().is_ok());
}
#[test]
fn joint_new_upload_and_replay_have_one_copy_boundary_and_descriptor_mismatch_rejects() {
    let mut layout = layout(true);
    let mut textures = layout.textures.to_vec();
    let mut existing = textures[0].clone();
    existing.key = "c".into();
    textures.push(existing);
    layout.textures = textures.into();
    layout.texture_root_slots = Arc::from([0, 0, 2]);
    layout.texture_allocation_ids = Arc::from([None, None, Some(8)]);
    validate(&layout).unwrap();
    let replay = fg::TextureStreamingGraphTexture {
        allocation_id: 8,
        logical_bytes: 84,
        extent: [4, 4],
        mip_count: 3,
        format: MaterialGraphTextureFormat::Rgba8UnormSrgb,
    };
    let writes = fg::TextureStreamingGraphLayout::new(vec![replay]).unwrap();
    let (g, m) = graph(&layout);
    let (g, _) = fg::texture_streaming::extend_for_occlusion_query(g, m, &writes, &layout).unwrap();
    let uploads = g
        .passes()
        .filter(|p| p.name == "SceneUpload")
        .collect::<Vec<_>>();
    assert_eq!(uploads.len(), 1);
    assert_eq!(uploads[0].outputs.len(), 2);
    assert!(g.topological_sort().is_ok());
    let bad = fg::TextureStreamingGraphLayout::new(vec![fg::TextureStreamingGraphTexture {
        extent: [8, 4],
        logical_bytes: 168,
        ..replay
    }])
    .unwrap();
    let (g, m) = graph(&layout);
    assert!(fg::texture_streaming::extend_for_occlusion_query(g, m, &bad, &layout).is_err());
}
#[test]
fn physical_alias_wrong_root_unproved_new_resource_and_duplicate_allocation_are_rejected() {
    let good = layout(false);
    let mut bad = Vec::new();
    let mut v = good.clone();
    v.texture_root_slots = Arc::from([1, 0]);
    bad.push(v);
    let mut v = good.clone();
    v.texture_root_slots = Arc::from([0]);
    bad.push(v);
    let mut v = good.clone();
    v.texture_allocation_ids = Arc::from([Some(7), Some(8)]);
    bad.push(v);
    let mut v = good.clone();
    v.texture_allocation_ids = Arc::from([None, None]);
    bad.push(v);
    let mut v = good.clone();
    v.texture_upload_roots = Arc::from([1]);
    bad.push(v);
    let mut v = good.clone();
    v.texture_root_slots = Arc::from([0, 1]);
    bad.push(v);
    let mut v = good.clone();
    let mut textures = v.textures.to_vec();
    textures[1].format = MaterialGraphTextureFormat::Rgba8Unorm;
    v.textures = textures.into();
    bad.push(v);
    validate(&good).unwrap();
    for value in bad {
        assert!(validate(&value).is_err());
    }
    assert_eq!(
        good.texture_root_slots.as_ref(),
        &[0, 0],
        "纯拒绝不改已获准目录"
    );
}
