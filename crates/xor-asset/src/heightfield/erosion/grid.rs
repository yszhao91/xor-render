//! 原样本的冷米制工作格；端点半控制体积使总面积等于原源横向跨度。
use super::super::{payload::invalid, HeightfieldPayload};
use xor_base::XorResult;
pub(super) struct Grid {
    pub width: usize,
    pub height: usize,
    pub spacing: [f64; 2],
    pub height_unit: f64,
    pub baseline: f64,
    pub terrain: Vec<f64>,
}
impl Grid {
    pub fn new(
        source: &HeightfieldPayload,
        spacing: [f32; 2],
        height_unit: f32,
        cancel: &impl Fn() -> bool,
    ) -> XorResult<Self> {
        let mut baseline = f32::INFINITY;
        for row in source.heights().chunks(source.width() as usize) {
            check_cancel(cancel)?;
            baseline = row.iter().copied().fold(baseline, f32::min);
        }
        let baseline = f64::from(baseline);
        let mut terrain = allocate(source.heights().len(), 0.)?;
        for (target, source) in terrain
            .chunks_mut(source.width() as usize)
            .zip(source.heights().chunks(source.width() as usize))
        {
            check_cancel(cancel)?;
            for (target, source) in target.iter_mut().zip(source) {
                *target = (f64::from(*source) - baseline) * f64::from(height_unit);
            }
        }
        Ok(Self {
            width: source.width() as usize,
            height: source.height() as usize,
            spacing: spacing.map(f64::from),
            height_unit: f64::from(height_unit),
            baseline,
            terrain,
        })
    }
    pub fn len(&self) -> usize {
        self.terrain.len()
    }
    pub fn area(&self, i: usize) -> f64 {
        let x = i % self.width;
        let z = i / self.width;
        self.spacing[0]
            * self.spacing[1]
            * if x == 0 || x + 1 == self.width {
                0.5
            } else {
                1.
            }
            * if z == 0 || z + 1 == self.height {
                0.5
            } else {
                1.
            }
    }
    pub fn neighbor(&self, i: usize, dx: isize, dz: isize) -> Option<usize> {
        let x = (i % self.width).checked_add_signed(dx)?;
        let z = (i / self.width).checked_add_signed(dz)?;
        (x < self.width && z < self.height).then_some(z * self.width + x)
    }
    pub fn volume(&self, values: &[f64]) -> f64 {
        compensated(values.iter().enumerate().map(|(i, v)| v * self.area(i)))
    }
}
pub(super) fn allocate<T: Clone>(count: usize, value: T) -> XorResult<Vec<T>> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(count)
        .map_err(|_| invalid("侵蚀工作阵列分配失败"))?;
    result.resize(count, value);
    Ok(result)
}
pub(super) fn compensated(values: impl IntoIterator<Item = f64>) -> f64 {
    let (mut sum, mut correction) = (0., 0.);
    for v in values {
        let x = v - correction;
        let next = sum + x;
        correction = (next - sum) - x;
        sum = next;
    }
    sum
}
pub(super) fn check_cancel(cancel: &impl Fn() -> bool) -> XorResult<()> {
    if cancel() {
        Err(invalid("侵蚀已取消，原源保持不变"))
    } else {
        Ok(())
    }
}
