//! 严格作者相机与兼容Orbit的已解析值；不把作者投影交给导航夹值。
use super::invalid;
use crate::{
    canvas::PhysicalCanvasRect,
    canvas_scene::CanvasSceneCamera,
    canvas_wgpu::{camera::OrbitCamera, CanvasRenderError},
};
use rcmg_core::Mat4;
use rcmg_game::{Vec3, Vec4};
mod sky;

#[derive(Debug, Clone, Copy)]
pub(in crate::canvas_wgpu) struct ViewCamera {
    pub(super) source: CanvasSceneCamera,
    pub(super) eye: Vec3,
    pub(super) forward: Vec3,
    pub(super) up: Vec3,
    pub(super) projection: Mat4,
    pub(super) inverse_projection: Mat4,
    pub(super) view_projection: Mat4,
    pub(super) inverse_view_projection: Mat4,
    pub(super) extent: [u32; 2],
    pub(super) projection_extent: [u32; 2],
}

impl ViewCamera {
    /// 验证实际作者投影，不对FOV/near/距离做隐式修正。
    pub(in crate::canvas_wgpu) fn from_scene(
        source: CanvasSceneCamera,
        extent: [u32; 2],
    ) -> Result<Self, CanvasRenderError> {
        let value = crate::canvas::author_camera::resolve_author_camera_parts(source, extent)
            .map_err(|reason| invalid("", reason))?;
        Self::resolved(
            source,
            value.eye,
            value.forward,
            value.up,
            value.projection,
            value.view_projection,
            extent,
        )
    }

    /// None入口直接保留Orbit已有VP运算与aspect夹值，绝不往返作者转换重算。
    pub(in crate::canvas_wgpu) fn from_orbit(
        camera: &OrbitCamera,
        extent: [u32; 2],
    ) -> Result<Self, CanvasRenderError> {
        if extent.contains(&0) {
            return Err(invalid("", "相机投影范围不能为空"));
        }
        let source = camera.scene_camera();
        let (_, forward, _) = camera.light_depth_camera();
        let (vp, projection) = camera.view_projection_parts(extent[0] as f32 / extent[1] as f32);
        Self::resolved(
            source,
            camera.eye(),
            vector(forward),
            vector(source.up.expect("Orbit导出完整上方向")),
            projection,
            vp,
            extent,
        )
    }

    fn resolved(
        source: CanvasSceneCamera,
        eye: Vec3,
        forward: Vec3,
        up: Vec3,
        projection: Mat4,
        view_projection: Mat4,
        extent: [u32; 2],
    ) -> Result<Self, CanvasRenderError> {
        let inverse_projection = projection.inverse();
        let inverse_view_projection = view_projection.inverse();
        if !finite(projection)
            || !finite(inverse_projection)
            || !finite(view_projection)
            || !finite(inverse_view_projection)
        {
            return Err(invalid("", "相机矩阵及逆矩阵必须有限且可逆"));
        }
        let result = Self {
            source,
            eye,
            forward,
            up,
            projection,
            inverse_projection,
            view_projection,
            inverse_view_projection,
            extent,
            projection_extent: extent,
        };
        result.validate_ray_extent()?;
        Ok(result)
    }

    /// 原rect相机左乘XY裁剪，Reverse-Z的z/w保持原样，原像素不因aspect改变而移动。
    pub(super) fn cropped(
        mut self,
        original: PhysicalCanvasRect,
        clipped: PhysicalCanvasRect,
    ) -> Result<Self, CanvasRenderError> {
        if original == clipped {
            return Ok(self);
        }
        let sx = original.width as f32 / clipped.width as f32;
        let sy = original.height as f32 / clipped.height as f32;
        let dx = (f64::from(original.x) - f64::from(clipped.x)) as f32;
        let dy = (f64::from(original.y) - f64::from(clipped.y)) as f32;
        let crop = Mat4::from_cols(
            Vec4::new(sx, 0.0, 0.0, 0.0),
            Vec4::new(0.0, sy, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(
                2.0 * dx / clipped.width as f32 + sx - 1.0,
                1.0 - sy - 2.0 * dy / clipped.height as f32,
                0.0,
                1.0,
            ),
        );
        self.projection = crop * self.projection;
        self.inverse_projection = self.projection.inverse();
        self.view_projection = crop * self.view_projection;
        self.inverse_view_projection = self.view_projection.inverse();
        self.extent = [clipped.width, clipped.height];
        if !finite(self.projection)
            || !finite(self.inverse_projection)
            || !finite(self.view_projection)
            || !finite(self.inverse_view_projection)
        {
            return Err(invalid("", "裁剪后相机矩阵必须有限且可逆"));
        }
        self.validate_ray_extent()?;
        Ok(self)
    }
}

pub(super) fn vector(value: [f32; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}
fn finite(value: Mat4) -> bool {
    [value.x_axis, value.y_axis, value.z_axis, value.w_axis]
        .into_iter()
        .all(|v| v.to_array().into_iter().all(f32::is_finite))
}
