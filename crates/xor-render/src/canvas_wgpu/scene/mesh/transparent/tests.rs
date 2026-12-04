//! 排序目录的真实冷装配、共享几何与动态实例变更合同。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneObject, CanvasSceneSnapshot};
use crate::canvas_wgpu::camera::OrbitCamera;
use crate::production::CompiledMaterialLibrary;
use std::collections::HashMap;

fn mesh() -> SceneMesh {
    let scene = CanvasSceneSnapshot {
        objects: (0..3)
            .map(|index| {
                let mut object = CanvasSceneObject::new(
                    format!("transparent-{index}"),
                    crate::canvas_scene::CanvasSceneShape::Cube,
                );
                object.position = [0.0, 0.0, index as f32 * 2.0];
                object.material.inline_surface.alpha_mode = if index < 2 {
                    RenderAlphaMode::Blend
                } else {
                    RenderAlphaMode::Opaque
                };
                object
            })
            .collect(),
        ..Default::default()
    };
    super::super::assembly::build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &super::super::PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    )
}

#[test]
fn cold_directory_contains_only_transparent_draws_and_shared_instances() {
    let mesh = mesh();
    assert_eq!(mesh.transparent.len(), 2);
    assert_eq!(mesh.instances.len(), 3);
    assert_eq!(mesh.transparent[0].center, mesh.transparent[1].center);
    assert!(
        mesh.transparent
            .iter()
            .all(|draw| mesh.batches[draw.batch].material.surface.alpha_mode
                == RenderAlphaMode::Blend)
    );
}

#[test]
fn sorting_uses_camera_depth_and_current_instance_transform() {
    let mut mesh = mesh();
    let camera = ViewCamera::from_orbit(&OrbitCamera::default(), [64, 64]).unwrap();
    let first = ordered_for_view(&mesh, &camera, Default::default());
    assert_eq!(first[0].instance, mesh.transparent[0].instance);
    let slot = first[0].instance as usize;
    mesh.instances[slot].model[3][2] = 50.0;
    let second = ordered_for_view(&mesh, &camera, Default::default());
    assert_ne!(second[0].instance, first[0].instance);
    assert_eq!(mesh.transparent.len(), 2);
}

#[test]
fn equal_depth_uses_original_source_order_across_texture_groups() {
    let scene = CanvasSceneSnapshot {
        objects: ["A", "B", "C"]
            .into_iter()
            .map(|id| {
                let mut object =
                    CanvasSceneObject::new(id, crate::canvas_scene::CanvasSceneShape::Cube);
                object.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
                object.material.inline_textures.base_color =
                    Some(if id == "B" { "texture-2" } else { "texture-1" }.into());
                object
            })
            .collect(),
        ..Default::default()
    };
    let mesh = super::super::assembly::build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &super::super::PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let camera = ViewCamera::from_orbit(&OrbitCamera::default(), [64, 64]).unwrap();
    let draws = ordered_for_view(&mesh, &camera, Default::default());
    let source = draws
        .iter()
        .map(|draw| {
            mesh.instance_objects[draw.instance as usize]
                .as_deref()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(source, ["A", "B", "C"]);
    assert_eq!(mesh.shadow_casters, 0, "Blend不冒充已投不透明影子");
}

#[test]
fn distance_reuses_transparent_subset_and_keeps_large_and_unknown_bounds() {
    use crate::canvas::CanvasVisibilityDistance;
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let policy = CanvasVisibilityDistance::MaxDistance(4.0);
    assert!(distance::visible(
        [0.0, 0.0, 5.0],
        [1.0; 3],
        &identity,
        [0.0; 3],
        policy
    ));
    assert!(!distance::visible(
        [0.0, 0.0, 5.5],
        [1.0; 3],
        &identity,
        [0.0; 3],
        policy
    ));
    assert!(distance::visible(
        [0.0, 0.0, 100.0],
        [100.0; 3],
        &identity,
        [0.0; 3],
        policy
    ));
    let mut mirrored = identity;
    mirrored[0][0] = -2.0;
    assert!(distance::visible(
        [6.0, 0.0, 0.0],
        [1.0; 3],
        &mirrored,
        [0.0; 3],
        policy
    ));
    assert!(distance::visible(
        [f64::NAN; 3],
        [1.0; 3],
        &identity,
        [0.0; 3],
        policy
    ));
    let mesh = mesh();
    let all = ordered_with_basis(&mesh, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0], Default::default());
    // 内置Cube边长2、默认scale=1：z=0/2的最近距离为4/2，接触上限必须保留。
    assert!(mesh.transparent.iter().all(|draw| draw.extent == [1.0; 3]));
    let touching = ordered_with_basis(&mesh, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0], policy);
    let culled = ordered_with_basis(
        &mesh,
        [0.0, 0.0, 5.0],
        [0.0, 0.0, -1.0],
        CanvasVisibilityDistance::MaxDistance(2.0),
    );
    assert_eq!(all.len(), 2);
    assert_eq!(touching.len(), 2, "距离4的Cube接触上限不能错误移除");
    assert_eq!(culled.len(), 1);
    assert_eq!(culled[0].instance, mesh.transparent[1].instance);
    assert_eq!(mesh.transparent.len(), 2, "每view筛选不能破坏冷来源目录");
}
