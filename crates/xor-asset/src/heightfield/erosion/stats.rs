//! 独立土量/雨水/蒸发平衡与f32量化界；报告冷算法事实，不假称渲染完成。
use super::super::HeightfieldPayload;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightfieldErosionProgress {
    Thermal { iteration: u32, total: u32 },
    Hydraulic { iteration: u32, total: u32 },
    Packing,
}
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct HeightfieldErosionStatistics {
    pub changed_samples: u64,
    pub thermal_transferred_m3: f64,
    pub soil_initial_m3: f64,
    pub soil_final_f64_m3: f64,
    pub soil_final_f32_m3: f64,
    pub eroded_m3: f64,
    pub deposited_m3: f64,
    pub final_settled_m3: f64,
    pub rainfall_m3: f64,
    pub evaporated_m3: f64,
    pub water_remaining_m3: f64,
    pub soil_balance_error_m3: f64,
    pub water_balance_error_m3: f64,
    pub f32_quantization_bound_m3: f64,
    pub min_height: f32,
    pub max_height: f32,
    /// 冷计算补偿和误差界；不是另一套材质/地形状态。
    #[serde(skip)]
    pub(super) compensation: [f64; 6],
}
#[derive(Debug, Clone)]
pub struct HeightfieldErosionResult {
    pub payload: HeightfieldPayload,
    pub statistics: HeightfieldErosionStatistics,
    pub plan: super::HeightfieldErosionPlan,
}

#[derive(Clone, Copy)]
pub(super) enum Metric {
    Thermal,
    Eroded,
    Deposited,
    Settled,
    Rain,
    Evaporated,
}
impl HeightfieldErosionStatistics {
    pub(super) fn record(&mut self, metric: Metric, value: f64) {
        let index = metric as usize;
        let target = match metric {
            Metric::Thermal => &mut self.thermal_transferred_m3,
            Metric::Eroded => &mut self.eroded_m3,
            Metric::Deposited => &mut self.deposited_m3,
            Metric::Settled => &mut self.final_settled_m3,
            Metric::Rain => &mut self.rainfall_m3,
            Metric::Evaporated => &mut self.evaporated_m3,
        };
        let x = value - self.compensation[index];
        let next = *target + x;
        self.compensation[index] = (next - *target) - x;
        *target = next;
    }
}
