//! 空基线须丢弃旧槽位代次和材质空闲表；全表实际回读只归一不同renderer的scope。
use super::super::resident_texture::fixtures;
use super::*;
use crate::canvas_scene::CanvasGizmoMode;
use crate::canvas_wgpu::scene::{gpu_scene::GpuSceneTables, instance_buffers::InstanceBuffers};
use crate::production::RenderSubmesh;

fn tables(renderer: &WgpuCanvasRenderer) -> &GpuSceneTables {
    let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
        panic!("需要实际Storage生产四表")
    };
    tables
}

fn fixture() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut source = fixtures::scene();
    source.objects[0].id = "removed".into();
    source.objects[0].selected = true;
    let mut hidden = source.objects[0].clone();
    hidden.id = "hidden".into();
    hidden.visible = false;
    hidden.selected = false;
    let mut proxy = hidden.clone();
    proxy.id = "pick-only".into();
    proxy.visible = true;
    proxy.renderable = false;
    source.objects.extend([hidden, proxy]);
    let mut assets = fixtures::assets([160, 80, 30, 255], 1, [37, 19], true);
    let mesh = &mut assets.meshes[0];
    let original = mesh.indices.to_vec();
    let count = original.len() as u32;
    mesh.indices = original.repeat(2).into();
    mesh.submeshes = vec![
        RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: count,
            material_slot: 0,
            default_material: None,
        },
        RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: count,
            index_count: count,
            material_slot: 1,
            default_material: None,
        },
    ];
    mesh.validate().unwrap();
    (source, assets)
}

#[test]
#[ignore = "真实GPU：完整身份/材质空基线、隐藏与pickproxy、多子网格/Gizmo全表、失效旧scope和fresh HDR"]
fn authoritative_recovery_replaces_namespace_and_all_actual_gpu_tables() {
    let (device, queue) = support::gpu_device(true);
    let config = support::config(262144);
    let (mut source, assets) = fixture();
    let mut renderer = support::configured(&device, &source, &assets, config);
    support::assert_layout(&renderer, true);
    renderer.set_gizmo_mode(CanvasGizmoMode::Move);
    support::draw(&mut renderer, &device, &queue, [64, 64]);
    support::settle(&mut renderer, &device);
    let removed = tables(&renderer).test_reference(0);
    // 正常结构更新先制造被复用槽位与非初始generation，再观察恢复真的从空基线开始。
    source.objects[0].id = "replacement".into();
    renderer.set_scene(&source);
    support::draw(&mut renderer, &device, &queue, [64, 64]);
    support::settle(&mut renderer, &device);
    let reused = tables(&renderer).test_reference(0);
    assert!(
        reused[1] > removed[1],
        "正常删增须先制造代次复用，selected对象/Gizmo可交换空闲槽位"
    );
    let old_buffers = state::buffers(&renderer);
    drop(frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap());
    support::assert_rebuild(&mut renderer, &device);
    let actual = support::draw(&mut renderer, &device, &queue, [64, 64]);
    assert!(
        renderer.diagnostics().uploaded_vertex_bytes > 0
            && renderer.diagnostics().uploaded_index_bytes > 0
    );
    for (old, new) in old_buffers.iter().zip(state::buffers(&renderer)) {
        assert_ne!(*old, new);
    }
    let current = tables(&renderer).test_reference(0);
    assert_eq!(current[1], 1);
    assert_ne!(current[2], reused[2]);
    assert_ne!(current[2], 0);
    tables(&renderer).test_interaction_invariants();
    tables(&renderer).test_material_invariants();
    let mut actual_tables = raw::tables(&renderer, &device, &queue);
    let references = &actual_tables[2];
    let metadata = &actual_tables[3];
    for draw in 0..renderer.scene.mesh.instances.len() {
        let reference = tables(&renderer).test_reference(draw);
        assert_eq!(&references[draw * 4..draw * 4 + 4], reference.as_slice());
        let row = &metadata[reference[0] as usize * 8..reference[0] as usize * 8 + 8];
        assert_eq!(&row[..3], &[1, 1, current[2]]);
        assert_eq!(reference[2], current[2]);
        assert!(reference[3] < renderer.scene.instance_buffers.material_memory().2);
    }
    assert!(
        tables(&renderer).test_object_count() >= 4,
        "隐藏、代理与Gizmo来源也须有完整身份"
    );
    assert_eq!(
        metadata
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|row| row[1] == 1)
            .count(),
        tables(&renderer).test_object_count()
    );
    let mut fresh = support::configured(&device, &source, &assets, config);
    fresh.set_gizmo_mode(CanvasGizmoMode::Move);
    let expected = support::draw(&mut fresh, &device, &queue, [64, 64]);
    support::compare("recovery-complete-namespace", &actual, &expected);
    let mut expected_tables = raw::tables(&fresh, &device, &queue);
    raw::normalize_scope(&mut actual_tables);
    raw::normalize_scope(&mut expected_tables);
    assert_eq!(
        actual_tables, expected_tables,
        "除独立scope，真实GPU矩阵/材质/引用/meta全部与fresh逐字相等"
    );
    raw::asset(
        &renderer,
        &device,
        &queue,
        &assets,
        "recovery-namespace-asset",
    );
    support::assert_settled(&mut renderer, &device);
    // 向真正生产表注入旧引用，只改临时身份，不改变合法CPU镜像；必须被真实VS拒绝。
    let background_source = CanvasSceneSnapshot {
        objects: Vec::new(),
        ..source.clone()
    };
    let mut empty = support::configured(&device, &background_source, &assets, config);
    let background = support::draw(&mut empty, &device, &queue, [64, 64]);
    let originals = (0..renderer.scene.mesh.instances.len())
        .map(|draw| tables(&renderer).test_reference(draw))
        .collect::<Vec<_>>();
    for (draw, reference) in originals.iter().enumerate() {
        let mut stale = *reference;
        stale[2] = reused[2];
        tables(&renderer).test_write_reference(&queue, draw, stale);
    }
    let stale = support::draw(&mut renderer, &device, &queue, [64, 64]);
    assert_eq!(stale, background, "旧命名域必须阻止所有表面/Gizmo绘制");
    for (draw, reference) in originals.into_iter().enumerate() {
        tables(&renderer).test_write_reference(&queue, draw, reference);
    }
    let restored = support::draw(&mut renderer, &device, &queue, [64, 64]);
    assert_eq!(restored, actual);
}
