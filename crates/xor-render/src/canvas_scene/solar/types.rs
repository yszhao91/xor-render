//! NOAA短式太阳位置的显式单位与日历合同；无时区数据库隐式推断。
/// 作者地理和当地民用时刻；北半球/东经为正，偏移为当地时间减UTC。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CanvasSolarParameters {
    pub latitude_degrees: f64,
    pub longitude_degrees: f64,
    pub year: u16,
    pub month: u8,
    pub day: u8,
    /// 当地十进制小时，范围[0,24)，调用者显式提供夏令时后的UTC偏移。
    pub local_hour: f64,
    pub utc_offset_hours: f64,
    /// 地理北默认世界-Z；沿Y向东旋转为正角，世界保持Y-up。
    pub north_rotation_degrees: f64,
}
impl Default for CanvasSolarParameters {
    fn default() -> Self {
        Self {
            latitude_degrees: 31.2304,
            longitude_degrees: 121.4737,
            year: 2026,
            month: 6,
            day: 21,
            local_hour: 12.0,
            utc_offset_hours: 8.0,
            north_rotation_degrees: 0.0,
        }
    }
}
impl CanvasSolarParameters {
    /// 无效日期及休眠参数同样拒绝，不能通过日期夹值改变作者含义。
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1901..=2099).contains(&self.year) || !(1..=12).contains(&self.month) {
            return Err("太阳日期要求1901..2099年和1..12月");
        }
        if self.day == 0 || self.day > month_days(self.year, self.month) {
            return Err("太阳日期不存在");
        }
        for value in [
            self.latitude_degrees,
            self.longitude_degrees,
            self.local_hour,
            self.utc_offset_hours,
            self.north_rotation_degrees,
        ] {
            if !value.is_finite() {
                return Err("太阳位置参数必须有限");
            }
        }
        if !(-90.0..=90.0).contains(&self.latitude_degrees)
            || !(-180.0..=180.0).contains(&self.longitude_degrees)
            || !(0.0..24.0).contains(&self.local_hour)
            || !(-14.0..=14.0).contains(&self.utc_offset_hours)
        {
            return Err("太阳纬度/经度/当地小时/UTC偏移超出范围");
        }
        Ok(())
    }
}
pub(super) const fn leap(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}
pub(super) const fn month_days(year: u16, month: u8) -> u8 {
    match month {
        2 => {
            if leap(year) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
/// 不含大气折射的几何太阳位置；只作可重复照明，分析认证另行标定。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasSolarPosition {
    /// 光线从太阳传播至世界的单位方向，可直接供原Directional/CSM消费。
    pub ray_direction: [f32; 3],
    pub elevation_degrees: f64,
    /// 地理北为零，向东顺时针，范围[0,360)。
    pub azimuth_degrees: f64,
    pub above_horizon: bool,
}
