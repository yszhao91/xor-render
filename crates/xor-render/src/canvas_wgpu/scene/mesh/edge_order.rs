//! 常量边线颜色允许交换提交顺序；混合颜色保留来源覆盖，不靠逐帧整表扫描判断。

use super::{SceneInstance, SceneMesh};

impl SceneMesh {
    pub(in crate::canvas_wgpu::scene) fn register_edge_tone(&mut self, instance: &SceneInstance) {
        self.edge_tones[edge_tone(instance)] += 1;
        self.tinted_instances += usize::from(instance.tint[..3] != [1.0; 3]);
    }

    pub(in crate::canvas_wgpu::scene) fn replace_instance(
        &mut self,
        draw: usize,
        instance: SceneInstance,
    ) {
        if self.instance_objects[draw].is_some() {
            self.tinted_instances -= usize::from(self.instances[draw].tint[..3] != [1.0; 3]);
            self.tinted_instances += usize::from(instance.tint[..3] != [1.0; 3]);
            let old = edge_tone(&self.instances[draw]);
            let next = edge_tone(&instance);
            if old != next {
                self.edge_tones[old] -= 1;
                self.edge_tones[next] += 1;
            }
        }
        self.instances[draw] = instance;
    }

    /// 白色常量只替代 RGB 的乘法单位元。材质参数行仍保留原色和发光。
    pub(in crate::canvas_wgpu::scene) fn neutral_rgb(&self) -> bool {
        self.white_vertices && self.tinted_instances == 0 && self.edge_tones[2] == 0
    }

    /// 与高亮 Fragment 判据一致；Delta 已维护计数，稳定帧不扫描实例集合。
    pub(in crate::canvas_wgpu::scene) fn has_highlight_edges(&self) -> bool {
        self.edge_tones[1] != 0 || self.edge_tones[2] != 0
    }

    pub(in crate::canvas_wgpu::scene) fn edges_share_tone(&self) -> bool {
        self.edge_tones.iter().filter(|count| **count > 0).count() <= 1
    }
}

pub(in crate::canvas_wgpu::scene) fn edge_tone(instance: &SceneInstance) -> usize {
    // 与 fs_edge/fs_highlight_edge 的独立交互标志及选择优先级保持一致。
    if instance.interaction_flags() & 2 != 0 {
        2
    } else if instance.interaction_flags() & 1 != 0 {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_scene::{
        CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
    };
    use crate::production::CompiledMaterialLibrary;
    use std::collections::HashMap;

    #[test]
    fn delta_selection_changes_order_classification_without_rebuilding_batches() {
        let mut scene = CanvasSceneSnapshot {
            objects: (0..3)
                .map(|i| CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube))
                .collect(),
            ..Default::default()
        };
        scene.objects[2].material.inline_surface.roughness = 0.1;
        let mut mesh = super::super::build_scene(
            &scene,
            CanvasGizmoMode::Hidden,
            &super::super::PrimitiveMeshes::new(),
            &HashMap::new(),
            &CompiledMaterialLibrary::default(),
            false,
        );
        let batches = mesh.batches.as_ptr();
        assert_eq!(mesh.edge_tones, [3, 0, 0]);
        assert!(!mesh.has_highlight_edges());
        assert!(mesh.edges_share_tone());
        let original = mesh.instances[0];
        let selected = SceneInstance {
            tint: [0.35, 1.25, 2.0, 1.0],
            ..original
        }
        .with_interaction(true, false);
        mesh.replace_instance(0, selected);
        assert_eq!(mesh.tinted_instances, 1);
        assert!(!mesh.neutral_rgb());
        assert_eq!(mesh.edge_tones, [2, 0, 1]);
        assert!(mesh.has_highlight_edges());
        assert!(!mesh.edges_share_tone());
        mesh.replace_instance(0, selected);
        assert_eq!(mesh.tinted_instances, 1);
        assert!(!mesh.neutral_rgb());
        assert_eq!(mesh.edge_tones, [2, 0, 1]);
        assert!(mesh.has_highlight_edges());
        mesh.replace_instance(0, original);
        assert_eq!(mesh.edge_tones, [3, 0, 0]);
        assert!(!mesh.has_highlight_edges());
        assert!(mesh.edges_share_tone());
        assert_eq!(mesh.batches.as_ptr(), batches);
    }

    #[test]
    fn emissive_and_hdr_tint_do_not_highlight_but_hover_and_selection_do() {
        let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
        object.position[1] = 8.0;
        object.material.inline_surface.emissive_strength = 12.0;
        object.material.inline_surface.base_color = [0.35, 1.25, 2.0, 1.0];
        let mut mesh = super::super::build_scene(
            &CanvasSceneSnapshot {
                objects: vec![object],
                ..Default::default()
            },
            CanvasGizmoMode::Hidden,
            &super::super::PrimitiveMeshes::new(),
            &HashMap::new(),
            &CompiledMaterialLibrary::default(),
            false,
        );
        assert!(!mesh.has_highlight_edges());
        let original = mesh.instances[0];
        mesh.replace_instance(0, original.with_interaction(false, true));
        assert_eq!(mesh.edge_tones, [0, 1, 0]);
        mesh.replace_instance(0, original.with_interaction(true, true));
        assert_eq!(mesh.edge_tones, [0, 0, 1]);
        mesh.replace_instance(0, original);
        assert!(!mesh.has_highlight_edges());
    }
}
