//! Alpha模式影响阴影PSO兼容，Storage阈值保持数值参数，不重复几何。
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
