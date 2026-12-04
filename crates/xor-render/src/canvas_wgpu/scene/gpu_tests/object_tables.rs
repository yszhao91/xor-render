//! GPU Scene 的身份防串用与多子网格共享数据，验证真实生产 Shader。

use super::super::gpu_scene::GpuSceneTables;
use super::super::instance_buffers::InstanceBuffers;
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate, CanvasSceneChangeLog};

fn tables(renderer: &WgpuCanvasRenderer) -> &GpuSceneTables {
    let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
        panic!("本专项需要设备实际授权四张 Storage 表")
    };
    tables
}

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实 GPU：删除、槽位复用、源切换和无效引用不能绘制错误对象"]
fn stale_generation_and_scope_are_rejected_by_production_shaders() {
    check_stale_generation_and_scope_are_rejected_by_production_shaders(false);
}

pub(super) fn check_stale_generation_and_scope_are_rejected_by_production_shaders(spatial: bool) {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: spatial,
            ..Default::default()
        },
    );
    let mut scene = CanvasSceneSnapshot {
        objects: vec![
            CanvasSceneObject::new("old", CanvasSceneShape::Cube),
            CanvasSceneObject::new("retained", CanvasSceneShape::Cube),
        ],
        ..Default::default()
    };
    scene.objects[1].visible = false;
    let mut log = CanvasSceneChangeLog::default();
    log.record_full();
    renderer.sync_scene(&scene, &log).unwrap();
    let valid = image(&mut renderer, &device, &queue);
    let old = tables(&renderer).test_reference(0);
    let mut empty = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let background = image(&mut empty, &device, &queue);
    assert_ne!(valid, background);

    scene.objects.remove(0);
    scene.objects[0].visible = true;
    log.record_full();
    renderer.sync_scene(&scene, &log).unwrap();
    image(&mut renderer, &device, &queue);
    tables(&renderer).test_write_reference(&queue, 0, old);
    assert_eq!(
        image(&mut renderer, &device, &queue),
        background,
        "已删除且尚未复用的槽位必须由 alive 校验阻止"
    );

    scene.objects[0].visible = false;
    scene
        .objects
        .push(CanvasSceneObject::new("new", CanvasSceneShape::Cube));
    log.record_full();
    renderer.sync_scene(&scene, &log).unwrap();
    renderer.scene.instance_cache.invalidate();
    image(&mut renderer, &device, &queue);
    let current = tables(&renderer).test_reference(0);
    assert_eq!(old[0], current[0]);
    assert_ne!(old[1], current[1]);
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        renderer.set_display_style(style);
        empty.set_display_style(style);
        let background = image(&mut empty, &device, &queue);
        for invalid in [
            old,
            [current[0], current[1], current[2] + 1, 0],
            [u32::MAX, 1, 1, 0],
        ] {
            tables(&renderer).test_write_reference(&queue, 0, invalid);
            assert_eq!(
                image(&mut renderer, &device, &queue),
                background,
                "{style:?} 不得串用失效身份"
            );
        }
        tables(&renderer).test_write_reference(&queue, 0, current);
        assert_ne!(image(&mut renderer, &device, &queue), background);
    }
    let mut other_source = CanvasSceneChangeLog::default();
    other_source.record_full();
    renderer.sync_scene(&scene, &other_source).unwrap();
    image(&mut renderer, &device, &queue);
    let switched = tables(&renderer).test_reference(0);
    assert_ne!(
        switched[2], current[2],
        "不同源流中的同名对象必须改变 GPU 命名域"
    );
    tables(&renderer).test_write_reference(&queue, 0, current);
    assert_eq!(
        image(&mut renderer, &device, &queue),
        image(&mut empty, &device, &queue)
    );
}

#[test]
#[ignore = "真实 GPU：多材质子网格共享对象表，独立字段上传与批次重排保持身份"]
fn submeshes_share_object_tables_and_update_only_changed_fields() {
    check_submeshes_share_object_tables_and_update_only_changed_fields(false);
}

pub(super) fn check_submeshes_share_object_tables_and_update_only_changed_fields(spatial: bool) {
    use crate::production::{
        RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, RenderSubmesh,
    };
    let (device, queue) = device(false);
    let asset = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "two-materials".into(),
        revision: 1,
        vertices: [
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ]
        .into_iter()
        .map(|position| RenderMeshVertex {
            position,
            normal: [0.0, 0.0, 1.0],
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        })
        .collect::<Vec<_>>()
        .into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        submeshes: (0..2)
            .map(|slot| RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: slot * 3,
                index_count: 3,
                material_slot: slot,
                default_material: None,
            })
            .collect(),
    };
    asset.validate().unwrap();
    let assets = RenderAssetSnapshot {
        meshes: vec![asset],
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot {
        objects: (0..2)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube);
                object.mesh_asset = Some("two-materials".into());
                object.position[0] = index as f32 * 2.5;
                object.material.inline_surface.double_sided = true;
                object
            })
            .collect(),
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: spatial,
            ..Default::default()
        },
    );
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let initial = image(&mut renderer, &device, &queue);
    assert_eq!(renderer.scene.mesh.instances.len(), 4);
    assert_eq!(tables(&renderer).test_object_count(), 2);
    assert_eq!(
        tables(&renderer).test_reference(0),
        tables(&renderer).test_reference(2)
    );
    assert_eq!(
        renderer.diagnostics().uploaded_instance_bytes,
        2 * 160 + 4 * 16
    );
    let id = tables(&renderer).test_reference(0);
    let geometry = renderer.scene.mesh.vertices.as_ptr();
    for selected in [Some(true), None] {
        let update = CanvasInstanceUpdate {
            object_id: "part-0".into(),
            selected,
            material_surface: None,
            hovered: None,
            layers: None,
            lighting_layers: None,
            shadow_caster_policy: None,
            position: selected.is_none().then_some([0.5, 0.2, 0.0]),
            rotation_degrees: selected.is_none().then_some([15.0, 20.0, 30.0]),
            scale: selected.is_none().then_some([1.5, 0.5, 1.0]),
        };
        let base_revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates: vec![update],
            })
            .unwrap();
        let changed = image(&mut renderer, &device, &queue);
        assert_ne!(changed, initial);
        assert_eq!(
            renderer.diagnostics().uploaded_instance_bytes,
            if selected.is_some() { 32 } else { 112 }
        );
        assert_eq!(renderer.diagnostics().instance_records_updated, 1);
        assert_eq!(renderer.diagnostics().instance_write_calls, 1);
        assert_eq!(renderer.scene.mesh.vertices.as_ptr(), geometry);
        assert_eq!(tables(&renderer).test_reference(0), id);
        let mut full = WgpuCanvasRenderer::new(&device, FORMAT, 1);
        full.set_assets(&assets);
        full.set_scene(&renderer.scene_snapshot);
        assert_eq!(changed, image(&mut full, &device, &queue));
    }
    scene = renderer.scene_snapshot.clone();
    let references = (0..4)
        .map(|draw| tables(&renderer).test_reference(draw))
        .collect::<Vec<_>>();
    scene.objects.reverse();
    scene.objects[0].material.inline_surface.roughness = 0.1;
    renderer.set_scene(&scene);
    image(&mut renderer, &device, &queue);
    for (draw, owner) in renderer.scene.mesh.instance_objects.iter().enumerate() {
        if owner.as_deref() == Some("part-0") {
            assert_eq!(tables(&renderer).test_reference(draw), id);
        }
    }
    assert_eq!(tables(&renderer).test_object_count(), 2);
    let changed_references = references
        .iter()
        .enumerate()
        .filter(|(draw, reference)| **reference != tables(&renderer).test_reference(*draw))
        .count();
    assert_eq!(
        renderer.diagnostics().uploaded_instance_bytes,
        changed_references as u64 * 16,
        "重排只改变绘制引用，不能重传未变的对象表"
    );
}
