//! 透视PSSM与正交线性split；blend的下一receiver必须覆盖同一前段过渡区。
use crate::{
    canvas_wgpu::{CanvasRenderError, views::ViewCamera},
    production::ShadowCascadeSettings,
};

pub(super) struct CascadeSplits {
    pub(super) near: f32,
    pub(super) far: [f32; 4],
    pub(super) blend_start: [f32; 4],
    pub(super) fit_near: [f32; 4],
    pub(super) distance: f32,
    pub(super) fade_start: f32,
}

pub(super) fn prepare(
    camera: ViewCamera,
    count: u32,
    settings: ShadowCascadeSettings,
) -> Result<CascadeSplits, CanvasRenderError> {
    let (_, _, [near, camera_far]) = camera.light_depth_camera();
    let distance = camera_far.min(settings.max_distance);
    if !matches!(count, 2 | 4) || distance <= near {
        return Err(invalid("级联有效最大距离必须大于实际相机near"));
    }
    let mut result = CascadeSplits {
        near,
        far: [0.0; 4],
        blend_start: [0.0; 4],
        fit_near: [0.0; 4],
        distance,
        fade_start: 0.0,
    };
    let (n, d) = (f64::from(near), f64::from(distance));
    let mut previous = near;
    for i in 0..count as usize {
        let fraction = (i + 1) as f64 / f64::from(count);
        let linear = n + (d - n) * fraction;
        let logarithmic = n * (d / n).powf(fraction);
        let next = if i + 1 == count as usize {
            distance
        } else if camera.is_orthographic() {
            linear as f32
        } else {
            (linear + f64::from(settings.split_lambda) * (logarithmic - linear)) as f32
        };
        if !next.is_finite() || next <= previous {
            return Err(invalid("级联split窄化后必须有限且严格递增"));
        }
        result.far[i] = next;
        result.blend_start[i] = (f64::from(next)
            - f64::from(settings.blend_fraction) * f64::from(next - previous))
            as f32;
        result.fit_near[i] = if i == 0 {
            near
        } else {
            result.blend_start[i - 1]
        };
        previous = next;
    }
    let last_near = result.far[count as usize - 2];
    result.fade_start = (d - f64::from(settings.fade_fraction) * (d - f64::from(last_near))) as f32;
    Ok(result)
}

pub(super) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidCanvasView {
        view_id: String::new(),
        reason,
    }
}
