//! 交互算法借统一相机数学；兼容Orbit和严格ViewCamera不复制拾取实现。
use super::*;
use crate::canvas_scene::CanvasLayerMask;
use rcmg_game::Vec3;
use rcmg_geometry::Ray;

pub(in crate::canvas_wgpu) trait InteractionCamera: Copy {
    fn ray(self, pointer: [f32; 2], aspect: f32) -> Ray;
    fn ray_segment(self, pointer: [f32; 2], aspect: f32) -> (Ray, f32);
    fn project(self, point: Vec3, aspect: f32) -> Option<[f32; 2]>;
    fn mask(self) -> Option<CanvasLayerMask>;
}
pub(in crate::canvas_wgpu) trait NavigableCamera: InteractionCamera {
    fn handle_input(&mut self, input: &CanvasPointerInput, aspect: f32) -> bool;
}
impl InteractionCamera for OrbitCamera {
    fn ray(self, pointer: [f32; 2], aspect: f32) -> Ray {
        OrbitCamera::ray(self, pointer, aspect)
    }
    fn ray_segment(self, pointer: [f32; 2], aspect: f32) -> (Ray, f32) {
        OrbitCamera::ray_segment(self, pointer, aspect)
    }
    fn project(self, point: Vec3, aspect: f32) -> Option<[f32; 2]> {
        OrbitCamera::project(self, point, aspect)
    }
    fn mask(self) -> Option<CanvasLayerMask> {
        None
    }
}
impl NavigableCamera for OrbitCamera {
    fn handle_input(&mut self, input: &CanvasPointerInput, aspect: f32) -> bool {
        OrbitCamera::handle_input(self, input, aspect)
    }
}
impl InteractionCamera for crate::canvas_wgpu::views::ViewCamera {
    fn ray(self, pointer: [f32; 2], _: f32) -> Ray {
        self.ray(pointer)
    }
    fn ray_segment(self, pointer: [f32; 2], _: f32) -> (Ray, f32) {
        self.ray_segment(pointer)
    }
    fn project(self, point: Vec3, _: f32) -> Option<[f32; 2]> {
        self.project(point)
    }
    fn mask(self) -> Option<CanvasLayerMask> {
        Some(self.scene_camera().cull_mask)
    }
}
