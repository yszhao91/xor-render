//! 提交Prelude写入的真实静态Uniform；实际Raster读取同paid allocation。
#[cfg(feature = "wgpu-backend")]
use super::{CompiledProductionGraph, ProductionGraphError};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub stride: u64,
    pub recipes: u32,
}
#[cfg(feature = "wgpu-backend")]
impl CompiledProductionGraph {
    pub(crate) fn wind_layout(&self) -> Option<WindGraphBuffer> {
        self.final_resources.wind
    }
    #[cfg(test)]
    pub(crate) fn with_wind_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Option<WindGraphBuffer>,
    ) -> Result<Self, ProductionGraphError> {
        if let Some(buffer) = layout {
            buffer.validate()?;
        }
        self.final_resources.wind = layout;
        self.recompile(config)
    }
}

#[cfg(feature = "wgpu-backend")]
impl WindGraphBuffer {
    pub(crate) fn validate(self) -> Result<(), ProductionGraphError> {
        if self.allocation_id == 0
            || self.recipes == 0
            || self.stride < 64
            || self.stride % 16 != 0
            || self.stride.checked_mul(u64::from(self.recipes)) != Some(self.logical_bytes)
        {
            return Err(ProductionGraphError::InvalidGraph(
                "风Uniform真实容量不一致".into(),
            ));
        }
        Ok(())
    }
}
