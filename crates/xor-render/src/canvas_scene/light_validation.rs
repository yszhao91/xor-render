//! 灯参数的纯门禁；冷包与真实局部灯编码复用原有数值边界。
pub(crate) fn validate_light_fields(light: &super::CanvasSceneLight) -> Result<(), &'static str> {
    if light
        .position
        .iter()
        .chain(&light.direction)
        .chain(&light.color)
        .copied()
        .chain([light.intensity, light.range, light.spot_outer_angle_degrees])
        .any(|value| !value.is_finite())
    {
        return Err("灯光参数必须有限");
    }
    if light.intensity > 0.0
        && (light.position.iter().any(|v| v.abs() > 1.0e12)
            || light.range > 1.0e12
            || light.color.iter().any(|v| *v < 0.0 || *v > 65_504.0))
    {
        return Err("灯光超出当前数值安全范围");
    }
    light.local_shadow.validate()?;
    if light.local_shadow.enabled {
        if light.kind == super::CanvasLightKind::Directional {
            return Err("方向灯使用方向阴影，不能启用局部阴影");
        }
        if light.range < 0.01
            || (light.kind == super::CanvasLightKind::Spot
                && !(1.0..=89.0).contains(&light.spot_outer_angle_degrees))
        {
            return Err("局部阴影range至少0.01；Spot半角必须1..=89度");
        }
    }
    Ok(())
}
