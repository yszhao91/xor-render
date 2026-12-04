//! 真实冷装配与PersistentInstances资格：交互/数值变化复用目录，光栅结构变化回退。
use super::*;
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
use crate::canvas_wgpu::scene::{
    instances::PersistentInstances,
    mesh::{PrimitiveMeshes, build_scene},
};
use crate::production::{CompiledMaterialLibrary, RenderAlphaMode};
use std::collections::HashMap;

#[test]
fn real_delta_reuses_cold_cache_and_rejects_raster_structure_changes() {
    let mut scene = CanvasSceneSnapshot {
        objects: [
            CanvasSceneShape::Cube,
            CanvasSceneShape::Sphere,
            CanvasSceneShape::Cube,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, shape)| CanvasSceneObject::new(format!("cold-{index}"), shape))
        .collect(),
        ..Default::default()
    };
    let mut input = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    // 常规装配不自动缓存；只有启用新模式的纯资源计划才调用build。
    assert!(input.indirect_runs.visible.surface.is_empty());
    input.indirect_runs = IndirectBatchRuns::build(&input).unwrap();
    let before = ranges(&input.indirect_runs.visible.surface);
    let surface_pointer = input.indirect_runs.visible.surface.as_ptr();
    let edges_pointer = input.indirect_runs.visible.edges.as_ptr();
    let batches_pointer = input.batches.as_ptr();
    let mut instances = PersistentInstances::default();
    instances.capture(&scene, &input, CanvasGizmoMode::Hidden);
    scene.objects[1].selected = true;
    scene.objects[1].hovered = true;
    scene.objects[1].position[0] = 3.0;
    scene.objects[1].material.inline_surface.roughness = 0.17;
    let delta = instances
        .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &input)
        .unwrap();
    for &(draw, value) in &delta.writes {
        input.replace_instance(draw as usize, value);
    }
    instances.commit(delta);
    assert!(
        !input.edges_share_tone(),
        "混色边线必须由原有路由转回来源顺序"
    );
    assert_eq!(ranges(&input.indirect_runs.visible.surface), before);
    assert_eq!(
        input.indirect_runs.visible.surface.as_ptr(),
        surface_pointer
    );
    assert_eq!(input.indirect_runs.visible.edges.as_ptr(), edges_pointer);
    assert_eq!(input.batches.as_ptr(), batches_pointer);
    for change in 0..3 {
        let mut incompatible = scene.clone();
        match change {
            0 => incompatible.objects[1].scale[0] = -1.0,
            1 => incompatible.objects[1].material.inline_surface.double_sided = true,
            2 => incompatible.objects[1].material.inline_surface.alpha_mode = RenderAlphaMode::Mask,
            _ => unreachable!(),
        }
        assert!(
            instances
                .plan_delta_with_mesh(&incompatible, &[1], CanvasGizmoMode::Hidden, true, &input)
                .is_none()
        );
    }
}
