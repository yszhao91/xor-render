//! 严格相机只在源变化时装入导航器，射线始终走CPU ViewCamera。
use super::*;
use rcmg_game::Vec3;
use rcmg_geometry::Ray;
#[derive(Clone, Copy)]
pub(super) struct ViewNavigation {
    pub(super) view: ViewCamera,
    pub(super) orbit: OrbitCamera,
}
impl ViewNavigation {
    pub(super) fn new(view: ViewCamera) -> Self {
        let mut orbit = OrbitCamera::default();
        orbit.apply_validated_view_camera(view);
        Self { view, orbit }
    }
    pub(super) fn reset_gesture(&mut self) {
        self.orbit.apply_validated_view_camera(self.view);
    }
    pub(super) fn refresh(&mut self) {
        let camera = CanvasSceneCamera {
            cull_mask: self.view.scene_camera().cull_mask,
            ..self.orbit.scene_camera()
        };
        self.view = ViewCamera::from_scene(camera, self.view.projection_extent())
            .expect("有效导航保持已验证投影");
    }
}
impl InteractionCamera for ViewNavigation {
    fn ray(self, pointer: [f32; 2], _: f32) -> Ray {
        self.view.ray(pointer)
    }
    fn ray_segment(self, pointer: [f32; 2], _: f32) -> (Ray, f32) {
        self.view.ray_segment(pointer)
    }
    fn project(self, point: Vec3, _: f32) -> Option<[f32; 2]> {
        self.view.project(point)
    }
    fn mask(self) -> Option<crate::canvas_scene::CanvasLayerMask> {
        Some(self.view.scene_camera().cull_mask)
    }
}
impl NavigableCamera for ViewNavigation {
    fn guide_orientation(&self) -> (Vec3, Vec3) {
        let (_, [x, y, z], _) = self.view.light_depth_camera();
        (Vec3::new(x, y, z), self.view.up())
    }
    fn guide_standard_view(&mut self, choice: crate::canvas_scene::CanvasStandardView) -> bool {
        self.orbit.standard_view(choice);
        self.refresh();
        self.reset_gesture();
        true
    }
    fn handle_input(&mut self, input: &CanvasPointerInput, aspect: f32) -> bool {
        let changed = self.orbit.handle_input(input, aspect);
        if changed {
            self.refresh();
        }
        changed
    }
}
