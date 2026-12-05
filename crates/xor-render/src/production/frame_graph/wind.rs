//! 提交Prelude写入的真实静态Uniform；实际Raster读取同paid allocation。
#[cfg(feature = "wgpu-backend")]
use super::{CompiledProductionGraph, ProductionGraphError};
#[cfg(feature = "wgpu-backend")]
use std::sync::Arc;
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
        self.wind
    }
    pub(crate) fn with_wind_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Option<WindGraphBuffer>,
    ) -> Result<Self, ProductionGraphError> {
        if let Some(b) = layout {
            if b.allocation_id == 0
                || b.recipes == 0
                || b.stride < 64
                || b.stride % 16 != 0
                || b.stride.checked_mul(u64::from(b.recipes)) != Some(b.logical_bytes)
            {
                return Err(ProductionGraphError::InvalidGraph(
                    "风Uniform真实容量不一致".into(),
                ));
            }
        }
        self.wind = layout;
        // 唯一最后重建路径已保Glass/Sheen/Skin/AO/Local/AST/M2/HISM/HLOD/Probe/GI。
        let lightmaps: Arc<_> = self.lightmaps.clone();
        self.with_lightmap_resources(config, lightmaps)
    }
}
