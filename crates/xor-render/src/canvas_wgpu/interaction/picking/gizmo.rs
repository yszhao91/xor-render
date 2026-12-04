//! 屏幕空间 Gizmo 拾取与拖动量。
use super::*;

pub(in crate::canvas_wgpu::interaction) fn pick_gizmo(
    camera: impl InteractionCamera,
    object: &CanvasSceneObject,
    pointer: [f32; 2],
    aspect_ratio: f32,
) -> Option<CanvasGizmoAxis> {
    let origin = vec3(object.position);
    [CanvasGizmoAxis::X, CanvasGizmoAxis::Y, CanvasGizmoAxis::Z]
        .into_iter()
        .filter_map(|axis| {
            let start = camera.project(origin, aspect_ratio)?;
            let direction = vec3(object.gizmo_basis.axis_direction(axis));
            let end = camera.project(origin + direction * GIZMO_LENGTH, aspect_ratio)?;
            Some((
                axis,
                distance_to_screen_segment(pointer, start, end, aspect_ratio),
            ))
        })
        .filter(|(_, distance)| *distance <= GIZMO_PICK_RADIUS)
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(axis, _)| axis)
}

pub(in crate::canvas_wgpu::interaction) fn drag_amount(
    camera: impl InteractionCamera,
    object: &CanvasSceneObject,
    active: &ActiveGizmo,
    current: [f32; 2],
    aspect_ratio: f32,
) -> Option<f32> {
    let origin = vec3(object.position);
    let direction = vec3(active.basis.axis_direction(active.axis));
    let start = camera.project(origin, aspect_ratio)?;
    let end = camera.project(origin + direction * GIZMO_LENGTH, aspect_ratio)?;
    let axis_screen = [end[0] - start[0], end[1] - start[1]];
    let screen_length = length2(axis_screen);
    if screen_length <= 1.0e-5 {
        return None;
    }
    let normalized_axis = [
        axis_screen[0] / screen_length,
        axis_screen[1] / screen_length,
    ];
    let pointer_delta = [current[0] - active.start[0], current[1] - active.start[1]];
    let normalized_drag = dot2(pointer_delta, normalized_axis) / screen_length;
    let amount = match active.mode {
        CanvasGizmoMode::Move => {
            return active.basis.author_distance(normalized_drag * GIZMO_LENGTH);
        }
        CanvasGizmoMode::Rotate => normalized_drag * 90.0,
        CanvasGizmoMode::Scale => normalized_drag,
        CanvasGizmoMode::Hidden => 0.0,
    };
    amount.is_finite().then_some(amount)
}

#[cfg(test)]
mod tests;
