//! 验证完整七角色、源范围、实际上限与活动视图；不猜测GPU活动命令数。
use super::{DrawCountGraphLayout, DrawCountGraphSource, DrawCountGraphUsage as U};
use crate::production::{MeshLodGraphState, ProductionGraphError, ProductionRendererConfig};

impl DrawCountGraphLayout {
    pub(in crate::production::frame_graph) fn validate(
        &self,
        config: ProductionRendererConfig,
        lod: MeshLodGraphState,
    ) -> Result<(), ProductionGraphError> {
        let valid = if !self.enabled() {
            *self == Self::default()
        } else {
            let usages = [
                U::Storage,
                U::Storage,
                U::Storage,
                U::StorageIndirect,
                U::StorageIndirect,
                U::Uniform,
                U::Uniform,
            ];
            let source_valid = match self.source {
                Some(DrawCountGraphSource::Visibility) => lod == MeshLodGraphState::Disabled,
                Some(DrawCountGraphSource::MeshLod) => lod == MeshLodGraphState::Render,
                None => false,
            };
            let depth = self.source_depth_bytes;
            let expected = (u64::from(self.source_bins) * 40 * 16).checked_add(depth);
            let mut identities = std::collections::HashSet::new();
            let source = self.source_args.as_ref();
            source_valid
                && config.gpu_multi_draw
                && config.gpu_visibility
                && self.active_view_mask != 0
                && self.active_view_mask >> 16 == 0
                && self.entries > 0
                && self.runs > 0
                && self.source_bins > 0
                && self.maximum_commands >= 2
                && self.params_stride >= 112
                && self.params_stride.is_multiple_of(16)
                && self.stage_stride >= 16
                && self.stage_stride.is_multiple_of(16)
                && source.is_some_and(|b| {
                    b.allocation_id != 0
                        && b.usage == U::StorageIndirect
                        && (depth == 0 || self.source == Some(DrawCountGraphSource::Visibility))
                        && depth.is_multiple_of(Self::DEPTH_RUN_BYTES)
                        && depth / Self::DEPTH_RUN_BYTES <= u64::from(self.source_bins)
                        && expected == Some(b.logical_bytes)
                        && identities.insert(b.allocation_id)
                })
                && self.buffers.len() == 7
                && self.buffers.iter().zip(usages).all(|(b, usage)| {
                    b.allocation_id != 0
                        && b.logical_bytes != 0
                        && b.usage == usage
                        && identities.insert(b.allocation_id)
                })
                && self.buffers[0].logical_bytes == u64::from(self.entries) * 8
                && self.buffers[1].logical_bytes == u64::from(self.runs) * 16
                && self.buffers[2].logical_bytes >= u64::from(self.entries) * 4
                && self.buffers[3].logical_bytes == u64::from(self.entries) * 20 * 16
                && self.buffers[4].logical_bytes == u64::from(self.runs) * 4 * 16
                && self.params_stride.checked_mul(16) == Some(self.buffers[5].logical_bytes)
                && self.buffers[6]
                    .logical_bytes
                    .is_multiple_of(self.stage_stride)
                && (1..=6).contains(&(self.buffers[6].logical_bytes / self.stage_stride))
        };
        if valid {
            Ok(())
        } else {
            Err(ProductionGraphError::InvalidGraph(
                "GPU绘制压缩必须具有同次Args、七角色、实际数量上限和活跃视图".into(),
            ))
        }
    }
}
