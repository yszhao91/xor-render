//! 已解析相机的Shader及输入数学；所有消费者共享同一个逆投影。
use super::{camera::vector, invalid, ViewCamera};
use crate::{
    canvas_scene::{CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::CanvasRenderError,
};
use rcmg_core::Mat4;
use rcmg_game::{Vec3, Vec4};
use rcmg_geometry::Ray;

impl ViewCamera {
    /// 实际已裁剪投影；历史资格只比较P，不把连续相机TRS误当投影修订。
    pub(in crate::canvas_wgpu) fn projection(self) -> Mat4 {
        self.projection
    }
    pub(in crate::canvas_wgpu) fn view_projection(self) -> Mat4 {
        self.view_projection
    }
    pub(in crate::canvas_wgpu) fn inverse_view_projection(self) -> Mat4 {
        self.inverse_view_projection
    }
    pub(in crate::canvas_wgpu) fn eye(self) -> Vec3 {
        self.eye
    }
    pub(in crate::canvas_wgpu) fn up(self) -> Vec3 {
        self.up
    }
    pub(in crate::canvas_wgpu) fn scene_camera(self) -> CanvasSceneCamera {
        self.source
    }
    pub(in crate::canvas_wgpu) fn projection_extent(self) -> [u32; 2] {
        self.projection_extent
    }
    pub(in crate::canvas_wgpu) fn is_orthographic(self) -> bool {
        matches!(
            self.source.projection,
            CanvasProjection::Orthographic { .. }
        )
    }
    pub(in crate::canvas_wgpu) fn light_depth_camera(self) -> ([f32; 3], [f32; 3], [f32; 2]) {
        let (near, far) = match self.source.projection {
            CanvasProjection::Perspective { near, far, .. }
            | CanvasProjection::Orthographic { near, far, .. } => (near, far),
        };
        (
            [self.eye.x, self.eye.y, self.eye.z],
            [self.forward.x, self.forward.y, self.forward.z],
            [near, far],
        )
    }
    pub(in crate::canvas_wgpu) fn view_relative_direction(self, direction: Vec3) -> Vec3 {
        let right = self.forward.cross(self.up).normalize_or_zero();
        let up = right.cross(self.forward).normalize_or_zero();
        (right * direction.x + up * direction.y - self.forward * direction.z).normalize_or_zero()
    }
    pub(in crate::canvas_wgpu) fn project_world(self, world: [f32; 3]) -> Option<[f32; 2]> {
        self.project(vector(world))
    }
    pub(in crate::canvas_wgpu) fn project(self, world: Vec3) -> Option<[f32; 2]> {
        let clip = self.view_projection * Vec4::new(world.x, world.y, world.z, 1.0);
        crate::canvas::author_camera::projection::clip_to_viewport(clip)
    }
    /// 调用方输入须已通过FrameView映射或原request范围预检。
    pub(in crate::canvas_wgpu) fn ray(self, normalized: [f32; 2]) -> Ray {
        self.ray_segment(normalized).0
    }
    pub(in crate::canvas_wgpu) fn ray_segment(self, normalized: [f32; 2]) -> (Ray, f32) {
        let (near, far) = self.ray_points(normalized);
        (Ray::from_points(near, far), (far - near).length())
    }
    /// 同一VP保留原WebGPU深度；供像素线段最近点沿屏幕线性插值深度。
    pub(in crate::canvas_wgpu) fn project_world_depth(self, world: [f32; 3]) -> Option<[f32; 3]> {
        self.project_world_depth_weight(world)
            .map(|(point, _)| point)
    }
    /// 同一次VP乘法保留正clip.w；透视参数消费者不得以NDC t冒充native比例。
    pub(in crate::canvas_wgpu) fn project_world_depth_weight(
        self,
        world: [f32; 3],
    ) -> Option<([f32; 3], f32)> {
        let clip = self.view_projection * Vec4::new(world[0], world[1], world[2], 1.);
        crate::canvas::author_camera::projection::clip_to_viewport_depth(clip).map(|p| (p, clip.w))
    }
    /// 同一VP与唯一NDC插值Owner认证点/线见证，绝不经InverseVP往返。
    pub(in crate::canvas_wgpu) fn project_surface_sample(
        self,
        sample: crate::canvas_scene::CanvasSurfaceSample,
    ) -> Option<[f32; 3]> {
        use crate::canvas_scene::CanvasSurfaceSample;
        match sample {
            CanvasSurfaceSample::Point(point) => self.project_world_depth(point),
            CanvasSurfaceSample::Segment {
                endpoints,
                screen_fraction,
            } => Self::interpolate_projected_segment(
                [
                    self.project_world_depth(endpoints[0])?,
                    self.project_world_depth(endpoints[1])?,
                ],
                screen_fraction,
            ),
        }
    }
    /// 原CAD NDC屏幕比例插值只有一个正文；不把它当作世界/native比例。
    pub(in crate::canvas_wgpu) fn interpolate_projected_segment(
        [a, b]: [[f32; 3]; 2],
        t: f64,
    ) -> Option<[f32; 3]> {
        if !t.is_finite()
            || !(0.0..=1.0).contains(&t)
            || a.into_iter().chain(b).any(|v| !v.is_finite())
        {
            return None;
        }
        Some(std::array::from_fn(|i| {
            (f64::from(a[i]) * (1. - t) + f64::from(b[i]) * t) as f32
        }))
    }
    /// 当前view内的有限NDC点反投影；共享射线的唯一InverseVP正文。
    pub(in crate::canvas_wgpu) fn unproject_world(self, point: [f32; 3]) -> Option<[f32; 3]> {
        if point
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return None;
        }
        let world = self.unproject_raw(point);
        let world = [world.x, world.y, world.z];
        world.iter().all(|v| v.is_finite()).then_some(world)
    }
    fn unproject_raw(self, point: [f32; 3]) -> Vec3 {
        let x = point[0] * 2.0 - 1.0;
        let y = 1.0 - point[1] * 2.0;
        let v = self.inverse_view_projection * Vec4::new(x, y, point[2], 1.0);
        v.truncate() / v.w
    }
    fn ray_points(self, normalized: [f32; 2]) -> (Vec3, Vec3) {
        let point = |z| self.unproject_raw([normalized[0], normalized[1], z]);
        // 拾取仍从作者近端指向远端；只交换GPU深度端点，不反转正眼深度。
        (point(1.0), point(0.0))
    }
    pub(super) fn validate_ray_extent(self) -> Result<(), CanvasRenderError> {
        crate::canvas::author_camera::validate_inverse_rays(self.inverse_view_projection)
            .map_err(|reason| invalid("", reason))
    }
}

#[cfg(test)]
mod clip_tests;

#[cfg(test)]
mod element_tests;
