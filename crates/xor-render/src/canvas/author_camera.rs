//! 作者相机的纯数学权威；冷打包与真实GPU视图复用同一计算。
use crate::canvas_scene::CanvasSceneCamera;
use rcmg_core::Mat4;
use rcmg_game::{Vec3, Vec4};
mod parts;
pub(crate) mod projection;
pub(crate) use parts::ResolvedAuthorCamera;
use projection::projection;

pub(crate) fn resolve_author_camera(
    source: CanvasSceneCamera,
    extent: [u32; 2],
) -> Result<(Vec3, Vec3, Vec3, Mat4), &'static str> {
    let value = resolve_author_camera_parts(source, extent)?;
    Ok((value.eye, value.forward, value.up, value.view_projection))
}

/// 同次解析保留真实投影；GPU、输入与级联共享同版作者数学。
pub(crate) fn resolve_author_camera_parts(
    source: CanvasSceneCamera,
    extent: [u32; 2],
) -> Result<ResolvedAuthorCamera, &'static str> {
    if extent.contains(&0)
        || !source.position.into_iter().all(f32::is_finite)
        || !source.rotation_degrees.into_iter().all(f32::is_finite)
        || source
            .target
            .is_some_and(|v| !v.into_iter().all(f32::is_finite))
        || source
            .up
            .is_some_and(|v| !v.into_iter().all(f32::is_finite))
    {
        return Err("相机及非零投影范围必须有限");
    }
    let eye = vector(source.position);
    let rotation = source.rotation_degrees.map(f32::to_radians);
    let rotation = Mat4::from_rotation_z(rotation[2])
        * Mat4::from_rotation_y(rotation[1])
        * Mat4::from_rotation_x(rotation[0]);
    let forward = match source.target {
        Some(target) => vector(target) - eye,
        None => (rotation * Vec4::new(0.0, 0.0, -1.0, 0.0)).truncate(),
    };
    let length = forward.length();
    if !length.is_finite() || length <= 0.0 {
        return Err("相机观察方向不能退化或溢出");
    }
    let forward = forward / length;
    let up = source.up.map_or_else(
        || (rotation * Vec4::new(0.0, 1.0, 0.0, 0.0)).truncate(),
        vector,
    );
    let up_length = up.length();
    if !up_length.is_finite() || up_length <= 0.0 {
        return Err("相机上方向不能退化");
    }
    let up = up / up_length;
    if forward.cross(up).length_squared() <= 1.0e-12 {
        return Err("相机上方向不能平行观察方向");
    }
    let target = source.target.map_or(eye + forward, vector);
    let view = Mat4::look_at_rh(eye, target, up);
    let forward = Vec3::new(-view.x_axis.z, -view.y_axis.z, -view.z_axis.z);
    let aspect = extent[0] as f32 / extent[1] as f32;
    let projection = projection(source.projection, aspect)?;
    Ok(ResolvedAuthorCamera {
        eye,
        forward,
        up,
        projection,
        view_projection: projection * view,
    })
}

pub(crate) fn validate_inverse_rays(inverse: Mat4) -> Result<(), &'static str> {
    for normalized in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0], [0.5, 0.5]] {
        let x = normalized[0] * 2.0 - 1.0;
        let y = 1.0 - normalized[1] * 2.0;
        let point = |z| {
            let v = inverse * Vec4::new(x, y, z, 1.0);
            v.truncate() / v.w
        };
        // 相机固定WebGPU Reverse-Z；作者near/far仍按正眼深度递增。
        let (near, far) = (point(1.0), point(0.0));
        // 网格导数和投影弦仍使用 f32 平方距离。即使 CPU 范数支持重标定，
        // 相机发布也须保证同一段的平方长度在 GPU 可表示域内。
        let squared = (far - near).length_squared();
        if ![near.x, near.y, near.z].into_iter().all(f32::is_finite)
            || ![far.x, far.y, far.z].into_iter().all(f32::is_finite)
            || !squared.is_finite()
            || squared <= 0.0
        {
            return Err("相机近远平面射线必须有限且非退化");
        }
    }
    Ok(())
}

/// 1×1冷投影只验证作者数学；实际view尺寸仍在真实渲染前准入。
pub(crate) fn validate_author_camera(source: CanvasSceneCamera) -> Result<(), &'static str> {
    let (_, _, _, vp) = resolve_author_camera(source, [1, 1])?;
    let inverse = vp.inverse();
    if !finite_matrix(vp) || !finite_matrix(inverse) {
        return Err("相机矩阵及逆矩阵必须有限且可逆");
    }
    validate_inverse_rays(inverse)
}

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

pub(crate) fn finite_matrix(matrix: Mat4) -> bool {
    [matrix.x_axis, matrix.y_axis, matrix.z_axis, matrix.w_axis]
        .into_iter()
        .all(|column| column.to_array().into_iter().all(f32::is_finite))
}
