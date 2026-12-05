//! 相机专用有限Reverse-Z投影；不复用数学库的OpenGL透视或阴影投影。
use super::finite_matrix;
use crate::canvas_scene::CanvasProjection;
use xor_math::{Mat4, Vec4};

#[cfg(test)]
mod clip_tests;
#[cfg(test)]
mod tests;

/// 原作者参数先校验，再生成固定near=1/far=0的WebGPU投影；不夹值。
pub(crate) fn projection(value: CanvasProjection, aspect: f32) -> Result<Mat4, &'static str> {
    let (near, far) = match value {
        CanvasProjection::Perspective { near, far, .. }
        | CanvasProjection::Orthographic { near, far, .. } => (near, far),
    };
    if !near.is_finite() || !far.is_finite() || near <= 0.0 || far <= near {
        return Err("相机裁剪距离必须满足0<near<far");
    }
    if !aspect.is_finite() || aspect <= 0.0 {
        return Err("相机宽高比必须有限且为正");
    }
    let matrix = match value {
        CanvasProjection::Perspective {
            vertical_fov_degrees: fov,
            ..
        } => {
            if !fov.is_finite() || fov <= 0.0 || fov >= 180.0 {
                return Err("透视FOV必须在0与180度之间");
            }
            perspective_reverse_rh(fov.to_radians(), aspect, near, far)
        }
        CanvasProjection::Orthographic { vertical_size, .. } => {
            if !vertical_size.is_finite() || vertical_size <= 0.0 {
                return Err("正交视野高度必须有限且为正");
            }
            orthographic_reverse_rh(vertical_size, aspect, near, far)
        }
    };
    if !finite_matrix(matrix) {
        return Err("相机投影系数必须可表示为有限f32");
    }
    Ok(matrix)
}

/// 低层构造保留Orbit既有导航夹值政策；严格作者准入由projection负责。
pub(crate) fn perspective_reverse_rh(fov: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let scale = 1.0 / (fov * 0.5).tan();
    let (near64, far64) = (f64::from(near), f64::from(far));
    let span = far64 - near64;
    // 直接反向系数避免1-standard_depth消减；先求比值避免f32 near*far溢出。
    let a = (near64 / span) as f32;
    let b = (near64 * (far64 / span)) as f32;
    Mat4::from_cols(
        Vec4::new(scale / aspect, 0.0, 0.0, 0.0),
        Vec4::new(0.0, scale, 0.0, 0.0),
        Vec4::new(0.0, 0.0, a, -1.0),
        Vec4::new(0.0, 0.0, b, 0.0),
    )
}

/// 正交相机同样固定near=1/far=0；不改变独立shadow light P。
pub(crate) fn orthographic_reverse_rh(size: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let half_height = size * 0.5;
    let half_width = half_height * aspect;
    let (near64, far64) = (f64::from(near), f64::from(far));
    let span = far64 - near64;
    Mat4::from_cols(
        Vec4::new(2.0 * (half_width + half_width).recip(), 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 * (half_height + half_height).recip(), 0.0, 0.0),
        Vec4::new(0.0, 0.0, (1.0 / span) as f32, 0.0),
        Vec4::new(0.0, 0.0, (far64 / span) as f32, 1.0),
    )
}

/// 原WebGPU裁剪深度内的点转换为左上原点归一化视口坐标。
/// Reverse-Z只交换近远的深度映射，不改变0≤clip.z≤clip.w的裁剪合同。
/// 这里保留既有XY离屏值，供重投影等消费者判断；点击消费者须再核视口范围。
#[cfg(any(feature = "wgpu-backend", test))]
pub(crate) fn clip_to_viewport(clip: Vec4) -> Option<[f32; 2]> {
    clip_to_viewport_depth(clip).map(|p| [p[0], p[1]])
}

/// 原裁剪合同上的NDC深度；XY与既有投影使用同一次除法，不推测透视参数。
#[cfg(any(feature = "wgpu-backend", test))]
pub(crate) fn clip_to_viewport_depth(clip: Vec4) -> Option<[f32; 3]> {
    if !clip.to_array().into_iter().all(f32::is_finite)
        || clip.w <= 0.
        || clip.z < 0.
        || clip.z > clip.w
    {
        return None;
    }
    let point = [
        (clip.x / clip.w + 1.) * 0.5,
        (1. - clip.y / clip.w) * 0.5,
        clip.z / clip.w,
    ];
    point.into_iter().all(f32::is_finite).then_some(point)
}
