//! Canvas 三维视口的轨道相机数学。

use rcmg_core::Mat4;
use rcmg_game::{Vec3, Vec4};
mod adaptation;
mod input;
#[cfg(test)]
mod merged_tests;
mod navigation;
mod navigation_basis;
#[cfg(test)]
mod navigation_tests;
mod scale;

use crate::canvas::{CanvasPointerButton, CanvasPointerInput, CanvasPointerPhase};
use crate::canvas_scene::{CanvasProjection, CanvasSceneCamera, CanvasStandardView};

#[derive(Debug, Clone, Copy)]
pub(super) struct OrbitCamera {
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    fov_y_radians: f32,
    // 严格导航入口保留作者FOV原值，导出不经rad/degree往返改变其bits。
    author_fov_y_degrees: Option<f32>,
    strict_projection: bool,
    near: f32,
    far: f32,
    orthographic_size: Option<f32>,
    view_up: Vec3,
    locked_direction: Option<Vec3>,
    active_button: Option<CanvasPointerButton>,
    last_pointer: Option<(f32, f32)>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: 0.62,
            pitch: 0.24,
            distance: 11.5,
            target: Vec3::new(0.0, 0.9, 0.0),
            fov_y_radians: 48.0_f32.to_radians(),
            author_fov_y_degrees: None,
            strict_projection: false,
            near: 0.1,
            far: 100.0,
            orthographic_size: None,
            view_up: Vec3::Y,
            locked_direction: None,
            active_button: None,
            last_pointer: None,
        }
    }
}

impl OrbitCamera {
    pub(super) fn apply_scene_camera(&mut self, camera: CanvasSceneCamera) {
        self.author_fov_y_degrees = None;
        self.strict_projection = false;
        let eye = Vec3::new(camera.position[0], camera.position[1], camera.position[2]);
        if let Some(target) = camera.target {
            self.target = Vec3::new(target[0], target[1], target[2]);
            self.distance = (eye - self.target).length().max(0.1);
        } else {
            let forward = camera_forward(camera.rotation_degrees);
            self.distance = 10.0;
            self.target = eye + forward * self.distance;
        }
        let offset = eye - self.target;
        self.yaw = offset.x.atan2(offset.z);
        self.pitch = (offset.y / self.distance).clamp(-1.0, 1.0).asin();
        self.view_up = camera
            .up
            .map(|up| Vec3::new(up[0], up[1], up[2]).normalize_or_zero())
            .filter(|up| up.length_squared() > 1.0e-6)
            .unwrap_or(Vec3::Y);
        match camera.projection {
            CanvasProjection::Perspective {
                vertical_fov_degrees,
                near,
                far,
            } => {
                self.fov_y_radians = vertical_fov_degrees.clamp(10.0, 150.0).to_radians();
                self.near = near.clamp(0.001, 100.0);
                self.far = far.max(self.near + 0.01);
                self.orthographic_size = None;
                self.locked_direction = None;
            }
            CanvasProjection::Orthographic {
                vertical_size,
                near,
                far,
            } => {
                self.near = near.clamp(0.001, 100.0);
                self.far = far.max(self.near + 0.01);
                self.orthographic_size = Some(vertical_size.max(0.01));
                self.locked_direction = Some(if offset.length_squared() > 1.0e-6 {
                    offset.normalize()
                } else {
                    Vec3::Z
                });
            }
        }
        self.active_button = None;
        self.last_pointer = None;
    }

    pub(super) fn focus(&mut self, target: Vec3, radius: f32) -> bool {
        let radius = radius.max(0.5);
        self.target = target;
        self.distance = (radius * 4.2).max(0.05);
        // 构图主动移动导航相机，裁剪范围须容纳目标包围球；不能沿用小场景远面裁掉大地形。
        self.far = self.far.max(self.distance + radius * 1.25);
        self.near = self.near.min((self.distance - radius).max(0.001) * 0.5);
        if self.orthographic_size.is_some() {
            self.orthographic_size = Some(radius * 2.2);
        }
        self.active_button = None;
        self.last_pointer = None;
        true
    }

    /// 切换标准工程视图，保持目标点和当前屏幕尺度。
    pub(super) fn standard_view(&mut self, view: CanvasStandardView) -> bool {
        if self.orthographic_size.is_none() {
            self.orthographic_size =
                Some(2.0 * self.distance.max(0.1) * (self.fov_y_radians * 0.5).tan());
        }
        let (direction, up) = match view {
            CanvasStandardView::Front => (Vec3::new(0.0, 0.0, 1.0), Vec3::Y),
            CanvasStandardView::Back => (Vec3::new(0.0, 0.0, -1.0), Vec3::Y),
            CanvasStandardView::Left => (Vec3::new(-1.0, 0.0, 0.0), Vec3::Y),
            CanvasStandardView::Right => (Vec3::new(1.0, 0.0, 0.0), Vec3::Y),
            CanvasStandardView::Top => (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
            CanvasStandardView::Bottom => (Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
            CanvasStandardView::Isometric => (Vec3::new(1.0, 1.0, 1.0).normalize(), Vec3::Y),
        };
        self.locked_direction = Some(direction);
        self.view_up = up;
        self.yaw = direction.x.atan2(direction.z);
        self.pitch = direction.y.clamp(-1.0, 1.0).asin();
        self.active_button = None;
        self.last_pointer = None;
        true
    }

    pub(super) fn eye(self) -> Vec3 {
        if let Some(direction) = self.locked_direction {
            return self.target + direction * self.distance;
        }
        let horizontal = self.distance * self.pitch.cos();
        self.target
            + Vec3::new(
                horizontal * self.yaw.sin(),
                self.distance * self.pitch.sin(),
                horizontal * self.yaw.cos(),
            )
    }

    /// 导出与渲染后端无关的完整相机状态，供宿主持久化命名视图。
    pub(super) fn scene_camera(self) -> CanvasSceneCamera {
        let eye = self.eye();
        let forward = (self.target - eye).normalize_or_zero();
        let rotation_degrees = if forward.length_squared() > 1.0e-6 {
            [
                forward.y.clamp(-1.0, 1.0).asin().to_degrees(),
                (-forward.x).atan2(-forward.z).to_degrees(),
                0.0,
            ]
        } else {
            [0.0; 3]
        };
        let projection = match self.orthographic_size {
            Some(vertical_size) => CanvasProjection::Orthographic {
                vertical_size,
                near: self.near,
                far: self.far,
            },
            None => CanvasProjection::Perspective {
                vertical_fov_degrees: self
                    .author_fov_y_degrees
                    .unwrap_or_else(|| self.fov_y_radians.to_degrees()),
                near: self.near,
                far: self.far,
            },
        };
        CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
            position: [eye.x, eye.y, eye.z],
            rotation_degrees,
            target: Some([self.target.x, self.target.y, self.target.z]),
            up: Some([self.view_up.x, self.view_up.y, self.view_up.z]),
            projection,
        }
    }
}

fn camera_forward(rotation_degrees: [f32; 3]) -> Vec3 {
    let rotation = rotation_degrees.map(f32::to_radians);
    let matrix = Mat4::from_rotation_z(rotation[2])
        * Mat4::from_rotation_y(rotation[1])
        * Mat4::from_rotation_x(rotation[0]);
    (matrix * Vec4::new(0.0, 0.0, -1.0, 0.0))
        .truncate()
        .normalize_or_zero()
}

mod geometry;
#[cfg(test)]
mod tests;
