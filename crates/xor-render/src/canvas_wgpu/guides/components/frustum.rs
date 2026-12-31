//! 相机裁剪面、视场和正交高度，与场景相机共用已验证的正交基底。
use super::*;

impl<C: InteractionCamera> Projector<'_, C> {
    pub(super) fn frustum(
        &mut self,
        source: crate::canvas_scene::CanvasSceneCamera,
        editable: bool,
    ) {
        let [width, height] = self.extent;
        let Ok(cam) = ViewCamera::from_scene(source, [width as u32, height as u32]) else {
            return;
        };
        let (eye, direction, [near, far]) = cam.light_depth_camera();
        let (eye, forward) = (v(eye), v(direction));
        let right = forward.cross(cam.up()).normalize_or_zero();
        let up = right.cross(forward);
        let aspect = width / height;
        let (property, size, step) = match source.projection {
            CanvasProjection::Perspective {
                vertical_fov_degrees: fov,
                ..
            } => (Property::CameraFov, fov, 1.),
            CanvasProjection::Orthographic { vertical_size, .. } => (
                Property::CameraOrthoSize,
                vertical_size,
                (vertical_size * 0.05).max(0.002),
            ),
        };
        let half = |dist: f32, value: f32| {
            if property == Property::CameraFov {
                dist * (value.to_radians() * 0.5).tan()
            } else {
                value * 0.5
            }
        };
        let at = |distance, value, x, y| {
            let dist = displayed(distance);
            eye + forward * dist + (right * (x * aspect) + up * y) * half(dist, value)
        };
        let corners = |distance| {
            [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, y)| at(distance, size, x, y))
        };
        let n = corners(near);
        let f = corners(far);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.line(n[i], n[j], 1.6, [0.78, 0.96, 1., 0.9]);
            self.line(f[i], f[j], 1.5, BLUE);
            self.line(n[i], f[i], 1.3, [0.38, 0.89, 1., 0.63]);
        }
        self.mark(eye, BLUE);
        if !editable {
            return;
        }
        // 视场手柄放在靠近机身的截面，即使远面超出屏幕也仍有独立入口。
        let sample = (near + 1.5).min(far);
        let sides = [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)];
        let signed_step = if property == Property::CameraFov && size >= 178. {
            -step
        } else {
            step
        };
        self.handle(
            property,
            signed_step,
            sides.map(|(x, y)| (at(sample, size, x, y), at(sample, size + signed_step, x, y))),
            BLUE,
        );
        let step_near = (near * 0.12).max(0.005);
        let step_far = (far * 0.06).max(0.02);
        // 面中心随裁剪距离移动。对于超远镜头，在中线另外保留一个单调压缩的控制位置。
        let axis = |d| eye + forward * displayed(d);
        let far_control = |d: f32| eye + forward * (near.min(8.) + (d - near).max(0.).ln_1p());
        self.handle(
            Property::CameraNear,
            step_near,
            [(axis(near), axis(near + step_near))],
            [0.81, 1., 1., 1.],
        );
        self.handle(
            Property::CameraFar,
            step_far,
            [
                (axis(far), axis(far + step_far)),
                (far_control(far), far_control(far + step_far)),
            ],
            [0.48, 0.65, 1., 1.],
        );
    }
}
