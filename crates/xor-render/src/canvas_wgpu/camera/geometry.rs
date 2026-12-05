//! 相机投影/拾取几何；共享轨道相机状态，避免入口混入更多Shader合同。
use super::OrbitCamera;
use crate::canvas::author_camera::projection::{orthographic_reverse_rh, perspective_reverse_rh};
use xor_math::{Mat4, Ray, Vec3, Vec4};

impl OrbitCamera {
    /// 深度灯目录与投影使用同一look_at视图的负Z行，不能用Fragment.w代替正交深度。
    pub(in crate::canvas_wgpu) fn light_depth_camera(self) -> ([f32; 3], [f32; 3], [f32; 2]) {
        let eye = self.eye();
        let view = Mat4::look_at_rh(eye, self.target, self.view_up);
        let forward = [-view.x_axis.z, -view.y_axis.z, -view.z_axis.z];
        ([eye.x, eye.y, eye.z], forward, [self.near, self.far])
    }
    pub(in crate::canvas_wgpu) fn view_projection(self, aspect_ratio: f32) -> Mat4 {
        self.view_projection_parts(aspect_ratio).0
    }

    /// VP与P必须来自同次legacy/strict分支，保持既有P*V顺序。
    pub(in crate::canvas_wgpu) fn view_projection_parts(self, aspect_ratio: f32) -> (Mat4, Mat4) {
        // 严格view导航必须与原rect作者投影同源；legacy保留既有aspect夹值。
        let aspect_ratio = if self.strict_projection {
            aspect_ratio
        } else {
            aspect_ratio.max(0.1)
        };
        let view = Mat4::look_at_rh(self.eye(), self.target, self.view_up);
        let projection = if let Some(vertical_size) = self.orthographic_size {
            orthographic_reverse_rh(vertical_size, aspect_ratio, self.near, self.far)
        } else {
            perspective_reverse_rh(self.fov_y_radians, aspect_ratio, self.near, self.far)
        };
        (projection * view, projection)
    }

    pub(in crate::canvas_wgpu) fn ray(self, normalized: [f32; 2], aspect_ratio: f32) -> Ray {
        self.ray_segment(normalized, aspect_ratio).0
    }

    pub(in crate::canvas_wgpu) fn ray_segment(
        self,
        normalized: [f32; 2],
        aspect_ratio: f32,
    ) -> (Ray, f32) {
        let inverse = self.view_projection(aspect_ratio).inverse();
        let ndc_x = normalized[0] * 2.0 - 1.0;
        let ndc_y = 1.0 - normalized[1] * 2.0;
        let near = homogeneous_point(inverse * Vec4::new(ndc_x, ndc_y, 1.0, 1.0));
        let far = homogeneous_point(inverse * Vec4::new(ndc_x, ndc_y, 0.0, 1.0));
        (Ray::from_points(near, far), (far - near).length())
    }

    pub(in crate::canvas_wgpu) fn project_world(
        self,
        world: [f32; 3],
        aspect_ratio: f32,
    ) -> Option<[f32; 2]> {
        self.project(Vec3::new(world[0], world[1], world[2]), aspect_ratio)
    }

    pub(in crate::canvas_wgpu) fn project(
        self,
        world: Vec3,
        aspect_ratio: f32,
    ) -> Option<[f32; 2]> {
        let clip = self.view_projection(aspect_ratio) * Vec4::new(world.x, world.y, world.z, 1.0);
        crate::canvas::author_camera::projection::clip_to_viewport(clip)
    }
}

fn homogeneous_point(value: Vec4) -> Vec3 {
    let inverse_w = 1.0 / value.w;
    Vec3::new(
        value.x * inverse_w,
        value.y * inverse_w,
        value.z * inverse_w,
    )
}

impl OrbitCamera {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn view_relative_direction(self, direction: Vec3) -> Vec3 {
        let forward = (self.target - self.eye()).normalize_or_zero();
        if forward.length_squared() <= 1.0e-8 {
            return direction.normalize_or_zero();
        }
        let mut right = forward.cross(self.view_up).normalize_or_zero();
        if right.length_squared() <= 1.0e-8 {
            let fallback_up = if forward.y.abs() < 0.9 {
                Vec3::Y
            } else {
                Vec3::Z
            };
            right = forward.cross(fallback_up).normalize_or_zero();
        }
        let up = right.cross(forward).normalize_or_zero();
        (right * direction.x + up * direction.y - forward * direction.z).normalize_or_zero()
    }
}
