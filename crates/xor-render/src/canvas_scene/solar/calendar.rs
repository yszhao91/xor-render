//! 日历/时区的唯一入口。复用 Gregorian 日期，太阳、月球及天气读同一当地时刻。
use super::CanvasSolarParameters;
use chrono::{Datelike, Days, NaiveDate};
const GREGORIAN_CYCLE_DAYS: u64 = 146_097;
fn date(p: CanvasSolarParameters) -> NaiveDate {
    NaiveDate::from_ymd_opt(i32::from(p.year), u32::from(p.month), u32::from(p.day))
        .expect("日期必须先验证")
}
impl CanvasSolarParameters {
    fn validate_elapsed(self, elapsed: f64) -> Result<(), &'static str> {
        self.validate()?;
        if !elapsed.is_finite() || elapsed < 0. {
            return Err("推进的太阳日数须为非负有限值");
        }
        Ok(())
    }
    /// 气象季节只需公历年内日序与全年天数，按完整400年周期定位到等价日期。
    /// 弃去整周期后才与当地时刻合并，避免大跨度查询丢失作者的小时或午夜进位。
    pub(crate) fn gregorian_year_progress(self, elapsed: f64) -> Result<(f64, f64), &'static str> {
        self.validate_elapsed(elapsed)?;
        let local = elapsed % GREGORIAN_CYCLE_DAYS as f64 + self.local_hour / 24.;
        let epoch = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
        let offset = ((date(self) - epoch).num_days() + local.trunc() as i64)
            .rem_euclid(GREGORIAN_CYCLE_DAYS as i64);
        let equivalent = epoch + Days::new(offset as u64);
        let length = NaiveDate::from_ymd_opt(equivalent.year(), 12, 31)
            .unwrap()
            .ordinal();
        Ok((
            f64::from(equivalent.ordinal0()) + local.fract(),
            f64::from(length),
        ))
    }
    /// 在已支持的1901–2099历表内推进模拟太阳日。超过末日时保持历表最后一个可表示的当地时刻。
    pub fn after_solar_days(mut self, days: f64) -> Result<Self, &'static str> {
        self.validate_elapsed(days)?;
        if days == 0. {
            return Ok(self);
        }
        let origin = date(self);
        let end = NaiveDate::from_ymd_opt(2099, 12, 31).unwrap();
        let total = days + self.local_hour / 24.;
        let (out, hour) = if total.floor() > (end - origin).num_days() as f64 {
            (end, 24_f64.next_down())
        } else {
            (
                origin
                    .checked_add_days(Days::new(total.floor() as u64))
                    .unwrap(),
                24. * total.fract(),
            )
        };
        self.year = out.year() as u16;
        self.month = out.month() as u8;
        self.day = out.day() as u8;
        self.local_hour = hour;
        Ok(self)
    }
    /// 自J2000.0 (2000-01-01 12:00 UTC) 的日数，保留本地日期跨UTC午夜的分数日。
    pub(super) fn j2000_days(self) -> f64 {
        let epoch = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
        (date(self) - epoch).num_days() as f64
            + (self.local_hour - self.utc_offset_hours - 12.) / 24.
    }
}
