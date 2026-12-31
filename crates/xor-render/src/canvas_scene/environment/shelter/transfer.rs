//! 局部白天空漫反射传递。表在场景输入处一次校验，之后由投影和设备共享。
use serde::{Deserialize, Serialize};

const SCHEMA: &str = "xor.diffuse-transfer/1";
const SOLAR: &str = "xor.diffuse-transfer/2";
const OCTANTS: &str = "xor.diffuse-transfer/3";
const MAX_PROBES: usize = 262_144;

/// 米制外角起算的探针格，X 最快、Y 次之、Z 最慢。空格不代表黑色。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "Source")]
pub struct CanvasDiffuseTransfer(Source);

impl PartialEq for CanvasDiffuseTransfer {
    fn eq(&self, other: &Self) -> bool {
        // 构造和反序列化均拒绝非有限值。场景重新投影时共享表无需逐格重比。
        std::ptr::eq(self, other) || self.0 == other.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    schema: String,
    origin_m: [f64; 3],
    spacing_m: [f32; 3],
    resolution: [u32; 3],
    samples: Vec<Option<[f32; 4]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sun_transfer: Option<Vec<Option<[f32; 5]>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sun_octants: Option<Vec<Option<[f32; 9]>>>,
}

fn valid_response<const N: usize>(sun: &[Option<[f32; N]>], sky: &[Option<[f32; 4]>]) -> bool {
    sun.len() == sky.len()
        && sun.iter().zip(sky).all(|(a, b)| a.is_none() == b.is_none())
        && sun
            .iter()
            .flatten()
            .flatten()
            .all(|x| (0.0..=1.0).contains(x))
}

impl TryFrom<Source> for CanvasDiffuseTransfer {
    type Error = &'static str;

    fn try_from(source: Source) -> Result<Self, Self::Error> {
        let expected = match (&source.sun_transfer, &source.sun_octants) {
            (None, None) => SCHEMA,
            (Some(v), None) if valid_response(v, &source.samples) => SOLAR,
            (None, Some(v)) if valid_response(v, &source.samples) => OCTANTS,
            _ => return Err("太阳回弹仅允许一张与天空有效格对应、系数在 [0,1] 的方向表"),
        };
        if source.schema != expected {
            return Err("天空漫反射传递版本不支持");
        }
        let mut count = 1_usize;
        for axis in 0..3 {
            let cells = source.resolution[axis];
            let step = source.spacing_m[axis];
            let origin = source.origin_m[axis];
            if cells < 2 || cells as usize > MAX_PROBES / count {
                return Err("每轴至少两个探针，格点总数不能超过 262144");
            }
            count *= cells as usize;
            let extent = step * cells as f32;
            if !origin.is_finite()
                || !step.is_normal()
                || step <= 0.
                || !step.recip().is_normal()
                || !extent.is_finite()
                || !(origin + f64::from(extent)).is_finite()
                || origin + f64::from(step) <= origin
            {
                return Err("探针外角、正间距、覆盖范围须为可分辨的有限米制量");
            }
        }
        if source.samples.len() != count
            || source.samples.iter().all(Option::is_none)
            || source
                .samples
                .iter()
                .flatten()
                .flatten()
                .any(|x| !(0.0..=1.0).contains(x))
        {
            return Err("探针需覆盖整个网格且至少一个有效，RGB 和天空可见度均须在 [0,1]");
        }
        Ok(Self(source))
    }
}
impl CanvasDiffuseTransfer {
    /// RGB 为静态一次漫反射的球面平均传递，第四通道为余弦加权天空可见度。
    pub fn new(
        origin_m: [f64; 3],
        spacing_m: [f32; 3],
        resolution: [u32; 3],
        samples: Vec<Option<[f32; 4]>>,
    ) -> Result<Self, &'static str> {
        Source {
            schema: SCHEMA.into(),
            origin_m,
            spacing_m,
            resolution,
            samples,
            sun_transfer: None,
            sun_octants: None,
        }
        .try_into()
    }
    pub fn origin_m(&self) -> [f64; 3] {
        self.0.origin_m
    }
    pub fn spacing_m(&self) -> [f32; 3] {
        self.0.spacing_m
    }
    pub fn resolution(&self) -> [u32; 3] {
        self.0.resolution
    }
    pub fn samples(&self) -> &[Option<[f32; 4]>] {
        &self.0.samples
    }
    /// 仰角 20° 的 +X、−X、+Z、−Z 和天顶。存一次反射的方向传递，不含太阳照度及 1/π。
    pub fn with_sun_transfer(
        mut self,
        values: Vec<Option<[f32; 5]>>,
    ) -> Result<Self, &'static str> {
        self.0.schema = SOLAR.into();
        self.0.sun_octants = None;
        self.0.sun_transfer = Some(values);
        self.0.try_into()
    }
    pub fn sun_transfer(&self) -> Option<&[Option<[f32; 5]>]> {
        self.0.sun_transfer.as_deref()
    }
    /// 仰角 30° 依次 +X、−X、+Z、−Z、XZ 符号 ++、+−、−+、−−，最后一项为天顶。
    pub fn with_sun_octants(mut self, values: Vec<Option<[f32; 9]>>) -> Result<Self, &'static str> {
        self.0.schema = OCTANTS.into();
        self.0.sun_transfer = None;
        self.0.sun_octants = Some(values);
        self.0.try_into()
    }
    pub fn sun_octants(&self) -> Option<&[Option<[f32; 9]>]> {
        self.0.sun_octants.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_scene::CanvasWeatherShelter;

    #[test]
    fn shared_transfer_still_compares_replaced_solar_data() {
        let sky =
            CanvasDiffuseTransfer::new([0.; 3], [1.; 3], [2; 3], vec![Some([0.4; 4]); 8]).unwrap();
        let table = |last| {
            let mut sun = vec![Some([0.2; 9]); 8];
            sun[7].as_mut().unwrap()[8] = last;
            CanvasWeatherShelter::new(vec![], vec![])
                .unwrap()
                .with_diffuse_transfer(Some(sky.clone().with_sun_octants(sun).unwrap().into()))
        };
        let a = table(0.5);
        assert_eq!(a, a.clone());
        assert_eq!(a, table(0.5));
        assert_ne!(a, table(0.51));
    }

    #[test]
    fn diffuse_transfer_octants_require_exactly_one_aligned_table() {
        let grid =
            CanvasDiffuseTransfer::new([0.; 3], [1.; 3], [2; 3], vec![Some([0.4; 4]); 8]).unwrap();
        assert!(grid.clone().with_sun_octants(vec![None; 8]).is_err());
        let active = grid.with_sun_octants(vec![Some([0.2; 9]); 8]).unwrap();
        let mut doc = serde_json::to_value(&active).unwrap();
        assert_eq!(doc["schema"], OCTANTS);
        assert_eq!(
            serde_json::from_value::<CanvasDiffuseTransfer>(doc.clone()).unwrap(),
            active
        );
        doc["sun_transfer"] = serde_json::json!(vec![Some([0.1; 5]); 8]);
        assert!(serde_json::from_value::<CanvasDiffuseTransfer>(doc).is_err());
    }

    #[test]
    fn diffuse_transfer_rejects_displaced_or_unversioned_solar_coefficients() {
        let mut rows = vec![None; 8];
        rows[3] = Some([0.1; 4]);
        let grid = CanvasDiffuseTransfer::new([0.; 3], [1.; 3], [2; 3], rows).unwrap();
        let mut sun = vec![None; 8];
        sun[3] = Some([0.2; 5]);
        let valid = grid.clone().with_sun_transfer(sun.clone()).unwrap();
        let mut doc = serde_json::to_value(&valid).unwrap();
        assert_eq!(doc["schema"], SOLAR);
        assert_eq!(
            serde_json::from_value::<CanvasDiffuseTransfer>(doc.clone()).unwrap(),
            valid
        );
        doc["schema"] = SCHEMA.into();
        assert!(serde_json::from_value::<CanvasDiffuseTransfer>(doc).is_err());
        sun[3] = Some([1.01; 5]);
        assert!(grid.clone().with_sun_transfer(sun.clone()).is_err());
        sun[3] = None;
        assert!(grid.clone().with_sun_transfer(sun.clone()).is_err());
        sun.pop();
        assert!(grid.with_sun_transfer(sun).is_err());
    }

    #[test]
    fn diffuse_transfer_validates_storage_schema_and_legacy_shelter() {
        let mut rows = vec![None; 8];
        rows[3] = Some([0.3; 4]);
        let make = |step, n, rows| CanvasDiffuseTransfer::new([0.; 3], step, n, rows);
        for step in [0., -1., f32::NAN, f32::INFINITY, f32::MAX] {
            assert!(make([step; 3], [2; 3], rows.clone()).is_err());
        }
        for n in [[1, 2, 4], [2, 3, 2], [u32::MAX; 3]] {
            assert!(make([1.; 3], n, rows.clone()).is_err());
        }
        for x in [-0.0001, 1.0001, f32::NAN, f32::INFINITY] {
            assert!(make([1.; 3], [2; 3], vec![Some([x; 4]); 8]).is_err());
        }
        assert!(make([1.; 3], [2; 3], vec![None; 8]).is_err());
        let grid = make([1.; 3], [2; 3], rows).unwrap();
        let old = CanvasWeatherShelter::new(vec![], vec![]).unwrap();
        assert_eq!(
            serde_json::to_value(&old).unwrap(),
            serde_json::json!({"volumes":[],"portals":[]})
        );
        let current = old.clone().with_diffuse_transfer(Some(grid.into()));
        assert_ne!(old, current);
        let mut value = serde_json::to_value(&current).unwrap();
        assert_eq!(
            serde_json::from_value::<CanvasWeatherShelter>(value.clone()).unwrap(),
            current
        );
        value["diffuse_transfer"]["schema"] = "unknown".into();
        assert!(serde_json::from_value::<CanvasWeatherShelter>(value).is_err());
    }
}
