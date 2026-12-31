//! 组件参数拖动沿原 Gizmo 事件队列，绘制和命中使用同一投影参数。
use super::*;
use crate::canvas_wgpu::guides::components;

impl SceneInteractionController {
    pub(super) fn begin_component_guide(
        &mut self,
        camera: impl InteractionCamera,
        scene: &CanvasSceneSnapshot,
        pointer: [f32; 2],
        aspect: f32,
        outcome: &mut CanvasInputOutcome,
    ) -> bool {
        let (Some(height), Some(source)) = (self.guide_height, &self.guide_selection) else {
            return false;
        };
        let Some(handle) =
            components::hit(camera, [height * aspect, height], scene, source, pointer)
        else {
            return false;
        };
        let active = ActiveGizmo {
            object_id: source.entity_id.clone(),
            mode: CanvasGizmoMode::Hidden,
            axis: CanvasGizmoAxis::X,
            basis: crate::canvas_scene::CanvasGizmoBasis {
                units_per_author_unit: source.metres_per_author_unit,
                ..Default::default()
            },
            start: pointer,
            last_amount: 0.,
            coupling: CanvasGizmoCoupling::Property(handle.property),
            space: None,
            scalar: Some(handle),
        };
        outcome
            .gizmo_interactions
            .push(active.event(CanvasGizmoPhase::Begin));
        self.active_gizmo = Some(active);
        true
    }
}
