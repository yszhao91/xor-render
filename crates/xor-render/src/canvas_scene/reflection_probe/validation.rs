//! 有界目录在任何像素派生和GPU分配之前统一验证；没有截断、夹值或单位阵伪造。
use super::{
    CanvasReflectionProbeError as Error, CanvasReflectionProbeVolume as Volume,
    CanvasSceneReflectionProbe, MAX_CANVAS_REFLECTION_PROBES,
};

impl<Coordinate: Copy + Into<f64>> CanvasSceneReflectionProbe<Coordinate> {
    /// 关闭项仍保留并验证作者数值；只允许其缺少未选择的HDR引用。
    pub fn validate(&self) -> Result<(), Error> {
        if self.id.trim().is_empty() {
            return Err(Error::new("作者id不能为空"));
        }
        if self.position.iter().any(|&value| !value.into().is_finite()) {
            return Err(Error::new("源位置必须有限"));
        }
        if self.enabled && self.asset_key.is_none() {
            return Err(Error::new("启用项缺少HDR资产键"));
        }
        if self
            .asset_key
            .as_ref()
            .is_some_and(|key| key.validate().is_err())
        {
            return Err(Error::new("HDR资产键不合法"));
        }
        if (crate::canvas_scene::CanvasSceneEnvironment {
            rotation_xyzw: self.rotation,
            ..Default::default()
        })
        .world_to_environment_rows()
        .is_err()
        {
            return Err(Error::new("旋转必须有限且非零"));
        }
        if !self.blend_distance.is_finite() || self.blend_distance < 0.0 {
            return Err(Error::new("混合距离必须非负有限"));
        }
        if !self.intensity.is_finite() || !(0.0..=65504.0).contains(&self.intensity) {
            return Err(Error::new("反射强度须与原HDR环境相同，位于0到65504"));
        }
        if self.capture_offset.iter().any(|value| !value.is_finite()) {
            return Err(Error::new("捕获offset必须有限"));
        }
        match self.volume {
            Volume::Box { half_extents } => {
                if half_extents
                    .iter()
                    .any(|value| !value.is_finite() || *value <= 0.0)
                {
                    return Err(Error::new("盒半尺寸必须正有限"));
                }
                if self
                    .capture_offset
                    .iter()
                    .zip(half_extents)
                    .any(|(offset, extent)| offset.abs() >= extent)
                {
                    return Err(Error::new("捕获点必须严格位于代理盒内部"));
                }
            }
            Volume::Sphere { radius } => {
                if !radius.is_finite() || radius <= 0.0 {
                    return Err(Error::new("球半径必须正有限"));
                }
                let squared = self
                    .capture_offset
                    .iter()
                    .map(|&value| f64::from(value).powi(2))
                    .sum::<f64>();
                if squared >= f64::from(radius).powi(2) {
                    return Err(Error::new("捕获点必须严格位于代理球内部"));
                }
            }
        }
        Ok(())
    }
}

/// 在分配目录/像素前拒绝第三项；全目录同一次验证，不接受部分发布。
pub fn validate_reflection_probe_directory<Coordinate: Copy + Into<f64>>(
    probes: &[CanvasSceneReflectionProbe<Coordinate>],
) -> Result<(), Error> {
    if probes.len() > MAX_CANVAS_REFLECTION_PROBES {
        return Err(Error::new("第一层最多两个指定HDR探针"));
    }
    for (index, probe) in probes.iter().enumerate() {
        if let Err(mut error) = probe.validate() {
            error.index = Some(index);
            return Err(error);
        }
        if probes[..index].iter().any(|prior| prior.id == probe.id) {
            return Err(Error {
                index: Some(index),
                reason: "作者id重复",
            });
        }
    }
    Ok(())
}
