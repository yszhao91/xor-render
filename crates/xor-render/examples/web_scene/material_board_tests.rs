//! 作者夹具合同：独立覆盖实际资产引用、开关隔离、单位与缺源拒绝。
use super::*;

#[test]
fn matrix_uses_one_stable_mesh_and_complete_metal_roughness_domain() {
    let mut scene = CanvasSceneSnapshot::default();
    let mut assets = RenderAssetSnapshot::default();
    Board::Matrix
        .bind(false, &mut scene, &mut assets, None)
        .unwrap();
    assert_eq!(assets.meshes.len(), 1);
    assert_eq!(assets.materials.len(), 36);
    assert!(assets.materials.iter().all(|m| m.program.is_none()));
    for row in 0..6 {
        for col in 0..6 {
            let m = &assets.materials[row * 6 + col].surface;
            assert!((m.metallic - row as f32 * 0.2).abs() < 1e-6);
            assert!((m.roughness - col as f32 * 0.2).abs() < 1e-6);
        }
    }
    let old = assets.meshes[0].clone();
    Board::Matrix
        .bind(false, &mut scene, &mut assets, None)
        .unwrap();
    assert!(std::sync::Arc::ptr_eq(
        &old.vertices,
        &assets.meshes[0].vertices
    ));
    assert_eq!(scene.objects[0].scale, [0.5; 3]);
    assert!((scene.objects[1].position[0] - scene.objects[0].position[0] - 1.35).abs() < 1e-6);
}

#[test]
fn comparison_preserves_geometry_and_other_material_properties() {
    for board in [Board::Coat, Board::Transmission] {
        let mut scene = CanvasSceneSnapshot::default();
        let mut assets = RenderAssetSnapshot::default();
        board.bind(false, &mut scene, &mut assets, None).unwrap();
        let objects = scene.objects.clone();
        let before = assets.materials.clone();
        board.bind(true, &mut scene, &mut assets, None).unwrap();
        assert_eq!(scene.objects, objects);
        for (index, material) in before.iter().enumerate() {
            let old = &material.surface;
            let next = &assets.materials[index].surface;
            assert_eq!(old.base_color, next.base_color);
            assert_eq!(old.roughness, next.roughness);
            assert_eq!(old.alpha_mode, next.alpha_mode);
            assert_eq!(old.ior, next.ior);
            if index < 3 {
                assert_eq!(old, next);
            } else {
                assert_ne!(old, next);
            }
        }
    }
}

#[test]
fn missing_normal_source_is_rejected_before_modifying_scene_or_assets() {
    let mut scene = CanvasSceneSnapshot::default();
    let mut assets = RenderAssetSnapshot::default();
    Board::Matrix
        .bind(false, &mut scene, &mut assets, None)
        .unwrap();
    let objects = scene.objects.clone();
    let materials = assets.materials.clone();
    assert!(
        Board::Normal
            .bind(false, &mut scene, &mut assets, None)
            .is_err()
    );
    assert_eq!(scene.objects, objects);
    assert_eq!(assets.materials, materials);
}
