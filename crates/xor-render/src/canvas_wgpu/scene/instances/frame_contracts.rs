//! 镜像分类与材质标志在只读计划/原子提交间保持一致。
use super::super::mesh::{PrimitiveMeshes, build_scene};
use super::*;
use crate::production::CompiledMaterialLibrary;
use xor_math::{Mat4, Vec3};

#[test]
fn mask_threshold_delta_keeps_k_plan_and_mode_change_requires_rebatch() {
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    scene.objects[0].material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    let cache = capture(&scene);
    scene.objects[0].material.inline_surface.alpha_cutoff = 0.75;
    let changes = cache
        .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
        .unwrap();
    assert!(changes.writes.is_empty());
    assert_eq!(changes.materials.len(), 1);
    assert_eq!(changes.materials[0].1.flags[3], 0.75);
    scene.objects[0].material.inline_surface.alpha_mode =
        crate::production::RenderAlphaMode::Opaque;
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .is_none()
    );
}

fn capture(scene: &CanvasSceneSnapshot) -> PersistentInstances {
    let mesh = build_scene(
        scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let mut cache = PersistentInstances::default();
    cache.capture(scene, &mesh, CanvasGizmoMode::Hidden);
    cache
}

#[test]
fn handedness_bytes_cover_extreme_finite_determinants_and_preserve_xyz() {
    for scale in [
        [-1.0, 2.0, 0.5],
        [-1.0, -2.0, 0.5],
        [-1e20, 1e20, 1e20],
        [-1e-10, 1e-10, 1e-10],
    ] {
        let transform = Mat4::from_scale(Vec3::new(scale[0], scale[1], scale[2]));
        let instance = SceneInstance::new(transform, [1.0; 4]);
        let expected = if mirrored_scale(scale) { -1.0 } else { 1.0 };
        assert_eq!(instance.normal[0][3], expected);
        let bytes = bytemuck::bytes_of(&instance);
        assert_eq!(
            f32::from_le_bytes(bytes[76..80].try_into().unwrap()),
            expected
        );
        let original = transform.inverse().transpose();
        let original = [
            original.x_axis.to_array(),
            original.y_axis.to_array(),
            original.z_axis.to_array(),
        ];
        for (axis, column) in original.iter().enumerate() {
            for (row, value) in column.iter().take(3).enumerate() {
                assert_eq!(instance.normal[axis][row].to_bits(), value.to_bits());
            }
        }
    }
}

#[test]
fn parity_crossing_requires_rebuild_without_mutating_pending_cache() {
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let mut cache = capture(&scene);
    scene.objects[0].scale = [-1.0, 2.0, 0.5];
    for _ in 0..2 {
        assert!(
            cache
                .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
                .is_none()
        );
        assert_eq!(cache.records[0].state.scale, [1.0; 3]);
    }
    cache = capture(&scene);
    scene.objects[0].scale = [-2.0, 3.0, 0.7];
    let plan = cache
        .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
        .unwrap();
    assert_eq!(plan.writes.len(), 1);
    assert!(plan.writes[0].1.mirrored());
    cache.commit(plan);
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .unwrap()
            .writes
            .is_empty()
    );
    scene.objects[0].scale = [-2.0, -3.0, 0.7];
    assert!(cache.plan(&scene, CanvasGizmoMode::Hidden).is_none());
    scene.objects[0].visible = false;
    let hidden = capture(&scene);
    scene.objects[0].scale = [-2.0, 3.0, 0.7];
    assert!(
        hidden
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .unwrap()
            .writes
            .is_empty()
    );
}

#[test]
fn numeric_material_delta_keeps_normal_texture_and_double_sided_flags() {
    let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    object.material.inline_textures.normal = Some("actual-normal".into());
    object.material.inline_surface.double_sided = true;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let mut cache = capture(&scene);
    scene.objects[0].material.inline_surface.normal_scale = 0.25;
    let plan = cache
        .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
        .unwrap();
    assert_eq!(plan.materials.len(), 1);
    assert_eq!(plan.materials[0].1.flags, [0.0, 1.0, 1.0, -1.0]);
    assert_eq!(plan.materials[0].1.pbr[3], 0.25);
    cache.commit(plan);
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .unwrap()
            .materials
            .is_empty()
    );
}
