//! 导航控制器只在换作者相机时适配；保持完整投影值，不用于渲染解析。
use super::OrbitCamera;
use crate::{canvas_scene::CanvasProjection, canvas_wgpu::views::ViewCamera};
use rcmg_game::Vec3;

impl OrbitCamera {
    pub(in crate::canvas_wgpu) fn apply_validated_view_camera(&mut self, view: ViewCamera) {
        self.strict_projection = true;
        let source = view.scene_camera();
        let eye = view.eye();
        let (_, forward, _) = view.light_depth_camera();
        let forward = Vec3::new(forward[0], forward[1], forward[2]);
        self.target = source.target.map_or(eye + forward * 10.0, |target| {
            Vec3::new(target[0], target[1], target[2])
        });
        let offset = eye - self.target;
        self.distance = offset.length();
        self.yaw = offset.x.atan2(offset.z);
        self.pitch = (offset.y / self.distance).clamp(-1.0, 1.0).asin();
        self.view_up = source
            .up
            .map_or(view.up(), |up| Vec3::new(up[0], up[1], up[2]));
        let (near, far) = match source.projection {
            CanvasProjection::Perspective {
                vertical_fov_degrees,
                near,
                far,
            } => {
                self.fov_y_radians = vertical_fov_degrees.to_radians();
                self.author_fov_y_degrees = Some(vertical_fov_degrees);
                self.orthographic_size = None;
                self.locked_direction = None;
                (near, far)
            }
            CanvasProjection::Orthographic {
                vertical_size,
                near,
                far,
            } => {
                self.orthographic_size = Some(vertical_size);
                self.author_fov_y_degrees = None;
                self.locked_direction = Some(offset.normalize());
                (near, far)
            }
        };
        self.near = near;
        self.far = far;
        self.active_button = None;
        self.last_pointer = None;
    }
}
