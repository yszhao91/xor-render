//! 对象位姿的纯数学权威；GPU、拾取与冷包预检保持同一乘法顺序。
use rcmg_core::Mat4;
use rcmg_game::Vec3;

/// 原对象TRS数值权威；冷材质frame与GPU使用同一乘法顺序，不复制另一套姿态算法。
pub fn instance_transform(position: [f32; 3], rotation: [f32; 3], scale: [f32; 3]) -> Mat4 {
    let rotation = rotation.map(f32::to_radians);
    Mat4::from_translation(Vec3::new(position[0], position[1], position[2]))
        * Mat4::from_rotation_z(rotation[2])
        * Mat4::from_rotation_y(rotation[1])
        * Mat4::from_rotation_x(rotation[0])
        * Mat4::from_scale(Vec3::new(scale[0], scale[1], scale[2]))
}

pub(crate) fn validate_object_fields(
    object: &super::CanvasSceneObject,
) -> Result<(), &'static str> {
    object.gizmo_basis.validate()?;
    if object
        .position
        .iter()
        .chain(&object.rotation_degrees)
        .chain(&object.scale)
        .any(|v| !v.is_finite())
    {
        return Err("变换分量必须有限");
    }
    if object.keeps_render_geometry() && object.scale.contains(&0.0) {
        return Err("渲染对象变换必须可逆");
    }
    Ok(())
}
