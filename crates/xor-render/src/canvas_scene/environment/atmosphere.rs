//! 每帧解析后的天气着色输入。方向均从观察者指向天体，世界空间使用米。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CanvasAtmosphere {
    /// 天文暮光结束后的显示曝光补偿，单位 EV；不改变场景线性光照或 HDR 导出值。
    pub night_exposure_ev: f32,
    /// 太阳在地平线以上时相对项目曝光的补偿，单位 EV，默认 0 保留原有作者画面。
    pub daylight_exposure_ev: f32,
    pub sun_direction_world: [f32; 3],
    /// 可见月面受光比例（0新月，1满月）。
    pub moon_illuminated_fraction: f32,
    pub moon_direction_world: [f32; 3],
    pub cloud_coverage: f32,
    pub cloud_density: f32,
    /// 加到世界噪声坐标的积分修正，米，适用于变化风速。
    pub cloud_wind_offset_xz_m: [f32; 2],
    pub wind_xz_mps: [f32; 2],
    pub cloud_base_height_m: f64,
    pub cloud_thickness_m: f32,
    pub cloud_shadow_strength: f32,
    pub cloud_view_steps: u8,
    pub rain: f32,
    pub snow: f32,
    pub wetness: f32,
    pub snow_cover: f32,
    #[serde(default)]
    pub dust: f32,
    #[serde(default)]
    pub dust_cover: f32,
    pub lightning_flash: f32,
    /// 世界原点重定位的周期噪声相位，不写入作者文件。
    #[serde(skip)]
    pub cloud_origin_xz_m: [f32; 2],
}
impl Default for CanvasAtmosphere {
    fn default() -> Self {
        Self {
            night_exposure_ev: 0.,
            daylight_exposure_ev: 0.,
            sun_direction_world: [0., 1., 0.],
            moon_direction_world: [0., -1., 0.],
            moon_illuminated_fraction: 1.,
            cloud_coverage: 0.,
            cloud_density: 0.65,
            wind_xz_mps: [0.; 2],
            cloud_wind_offset_xz_m: [0.; 2],
            cloud_base_height_m: 1200.,
            cloud_thickness_m: 800.,
            cloud_shadow_strength: 0.65,
            cloud_view_steps: 6,
            rain: 0.,
            snow: 0.,
            wetness: 0.,
            snow_cover: 0.,
            dust: 0.,
            dust_cover: 0.,
            lightning_flash: 0.,
            cloud_origin_xz_m: [0.; 2],
        }
    }
}
impl CanvasAtmosphere {
    pub(crate) const CLOUD_PERIOD_M: f64 = 614_400.;
    /// 中心化坐标保留原点附近正负厘米的精度，云相位单位米。
    pub(crate) fn centered_phase_m(value: f64) -> f32 {
        let p = Self::CLOUD_PERIOD_M;
        let r = value % p;
        (if r >= p / 2. {
            r - p
        } else if r < -p / 2. {
            r + p
        } else {
            r
        }) as f32
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(-12.0..=12.0).contains(&self.daylight_exposure_ev) {
            return Err("天空日间曝光补偿必须位于 -12 至 12 EV");
        }
        if !(0.0..=12.0).contains(&self.night_exposure_ev) {
            return Err("夜间显示曝光补偿必须为0至12 EV");
        }
        for v in [self.sun_direction_world, self.moon_direction_world] {
            let norm = v.iter().map(|x| x * x).sum::<f32>();
            if !norm.is_finite() || (norm - 1.).abs() > 1e-4 {
                return Err("天气天体方向必须为单位向量");
            }
        }
        if [
            self.cloud_coverage,
            self.cloud_density,
            self.cloud_shadow_strength,
            self.rain,
            self.snow,
            self.wetness,
            self.snow_cover,
            self.dust,
            self.dust_cover,
            self.lightning_flash,
            self.moon_illuminated_fraction,
        ]
        .iter()
        .any(|v| !(0.0..=1.0).contains(v))
        {
            return Err("天气覆盖、密度、降水与积累必须在0..1");
        }
        if !(4..=16).contains(&self.cloud_view_steps)
            || !self.cloud_base_height_m.is_finite()
            || !(1.0..=100_000.0).contains(&self.cloud_thickness_m)
            || self
                .wind_xz_mps
                .iter()
                .any(|v| !(-200.0..=200.0).contains(v))
            || self
                .cloud_origin_xz_m
                .iter()
                .chain(&self.cloud_wind_offset_xz_m)
                .any(|v| !v.is_finite())
        {
            return Err("云层米制尺寸、风速、相位或步数无效");
        }
        Ok(())
    }
}
