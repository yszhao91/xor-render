//! 表面程序状态影响合批，Storage数值仍共享绑定/几何。
use super::*;
use crate::production::RenderAlphaMode;

#[test]
fn alpha_mode_separates_state_while_storage_groups_different_thresholds() {
    let scene = CanvasSceneSnapshot {
        objects: (0..3)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                if i > 0 {
                    object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
                    object.material.inline_surface.alpha_cutoff = i as f32 * 0.3;
                }
                object
            })
            .collect(),
        ..Default::default()
    };
    for storage in [true, false] {
        let mesh = build_scene(
            &scene,
            CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            &HashMap::new(),
            &CompiledMaterialLibrary::default(),
            storage,
        );
        assert_eq!(mesh.batches.len(), if storage { 2 } else { 3 });
        assert_eq!(mesh.vertices.len(), 24);
        assert_eq!(mesh.material_parameters.len(), 3);
        if storage {
            let masked = mesh
                .batches
                .iter()
                .find(|b| b.material.surface.alpha_mode == RenderAlphaMode::Mask)
                .unwrap();
            assert_eq!(masked.instances.len(), 2);
        }
    }
}

#[test]
fn optical_declaration_separates_program_rows_without_duplicating_bindings_or_geometry() {
    let mut scene = CanvasSceneSnapshot::default();
    for (index, ior) in [None, Some(1.5), Some(2.0)].into_iter().enumerate() {
        let mut object = CanvasSceneObject::new(format!("optics-{index}"), CanvasSceneShape::Cube);
        object.material.inline_surface.ior = ior;
        scene.objects.push(object);
    }
    let mut empty_texture_extension =
        CanvasSceneObject::new("empty-extension", CanvasSceneShape::Cube);
    empty_texture_extension.material.inline_textures.specular = Some(Default::default());
    scene.objects.insert(0, empty_texture_extension);
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    assert_eq!(mesh.batches.len(), 2);
    assert_eq!(mesh.vertices.len(), 24, "程序类别不能复制原网格");
    assert_eq!(mesh.material_parameters.len(), 3);
    assert_eq!(
        mesh.batches[0].material_key, mesh.batches[1].material_key,
        "程序类别不能变成两份相同资源绑定"
    );
    assert_eq!(
        mesh.batches
            .iter()
            .filter(|batch| batch.default_optics())
            .count(),
        1
    );
    assert_eq!(
        mesh.batches
            .iter()
            .find(|batch| !batch.default_optics())
            .unwrap()
            .instances
            .len(),
        3,
        "已声明扩展的不同IOR数值仍合批"
    );
}
