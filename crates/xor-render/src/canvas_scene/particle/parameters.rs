//! 参数全部是数据；GPU模拟是唯一粒子状态执行器。
use super::{CanvasParticleError, MAX_CANVAS_PARTICLES};

/// 加法、局部空间、无阴影的首层粒子。未提供透明Alpha排序或任意材质程序。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CanvasParticleParameters {
    pub playing: bool,
    pub capacity: u32,
    pub seed: u32,
    pub emission_rate: f32,
    pub lifetime: f32,
    pub speed: f32,
    pub spread_radians: f32,
    pub size: f32,
    pub gravity: [f32; 3],
    /// 线性辐射RGB与覆盖alpha；HDR存储的1/64只在实际输出处理一次。
    pub color: [f32; 4],
    /// 世界单位深度交界淡出；0关闭淡出，仍使用真实主图深度测试。
    pub soft_distance: f32,
}
impl Default for CanvasParticleParameters {
    fn default() -> Self {
        Self {
            playing: true,
            capacity: 1024,
            seed: 1,
            emission_rate: 24.0,
            lifetime: 2.0,
            speed: 1.0,
            spread_radians: 0.25,
            size: 0.15,
            gravity: [0.0, -0.5, 0.0],
            color: [1.0, 0.5, 0.1, 1.0],
            soft_distance: 0.2,
        }
    }
}
impl CanvasParticleParameters {
    /// Dormant参数也严格验证；合法作者数值不在GPU入口静默纠正。
    pub fn validate(self) -> Result<(), CanvasParticleError> {
        let fail = |reason| Err(CanvasParticleError(reason));
        if !(1..=MAX_CANVAS_PARTICLES).contains(&self.capacity) {
            return fail("粒子容量须为1..=1048576且仍受设备/原预算约束");
        }
        if !self.emission_rate.is_finite()
            || self.emission_rate < 0.0
            || self.emission_rate > self.capacity as f32 * 60.0
        {
            return fail("发射率须有限、非负且每固定步不超过容量");
        }
        if !self.lifetime.is_finite()
            || !(1.0 / 60.0..=600.0).contains(&self.lifetime)
            || !self.speed.is_finite()
            || !(0.0..=10000.0).contains(&self.speed)
            || !self.spread_radians.is_finite()
            || !(0.0..=std::f32::consts::FRAC_PI_2).contains(&self.spread_radians)
            || !self.size.is_finite()
            || self.size <= 0.0
            || self.size > 10000.0
            || !self.soft_distance.is_finite()
            || !(0.0..=10000.0).contains(&self.soft_distance)
            || self
                .gravity
                .into_iter()
                .any(|x| !x.is_finite() || x.abs() > 10000.0)
        {
            return fail("粒子寿命/速度/角度/尺寸/重力/软距离超出有限首用域");
        }
        if self.color[..3]
            .iter()
            .any(|x| !x.is_finite() || !(0.0..=65504.0).contains(x))
            || !self.color[3].is_finite()
            || !(0.0..=1.0).contains(&self.color[3])
        {
            return fail("粒子线性HDR颜色须非负且可表示，alpha须为0..=1");
        }
        Ok(())
    }
}
