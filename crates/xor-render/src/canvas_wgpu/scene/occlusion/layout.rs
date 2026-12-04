//! 完整Canvas尺寸的独立逐视图depth/HZB；保留原viewport原点，避免私有0原点改变光栅舍入。
use super::{OcclusionProducerError, error::sum};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PyramidLayout {
    pub(super) extent: [u32; 2],
    pub(super) mips: Vec<[u32; 2]>,
    pub(super) depth_bytes: u64,
    pub(super) hzb_bytes: u64,
}

impl PyramidLayout {
    pub(super) fn new(l: &wgpu::Limits, extent: [u32; 2]) -> Result<Self, OcclusionProducerError> {
        let [w, h] = extent;
        if w == 0
            || h == 0
            || w > l.max_texture_dimension_2d
            || h > l.max_texture_dimension_2d
            || w > (1 << 24)
            || h > (1 << 24)
        {
            return Err(OcclusionProducerError::InvalidInput(
                "producer输出尺寸不满足实际D2/精确viewport范围",
            ));
        }
        let mut mips = Vec::new();
        let mut size = extent;
        loop {
            mips.push(size);
            if size == [1, 1] {
                break;
            }
            size = [1.max(size[0] >> 1), 1.max(size[1] >> 1)];
        }
        let pixels = |[x, y]: [u32; 2]| {
            u64::from(x)
                .checked_mul(u64::from(y))
                .and_then(|n| n.checked_mul(4))
                .ok_or(OcclusionProducerError::CapacityOverflow)
        };
        let depth_bytes = pixels(extent)?;
        let hzb_bytes = sum(mips
            .iter()
            .copied()
            .map(pixels)
            .collect::<Result<Vec<_>, _>>()?)?;
        Ok(Self {
            extent,
            mips,
            depth_bytes,
            hzb_bytes,
        })
    }
}
