//! 冷计划只读描述与默认bank凭证消费；不新增资源状态或另一计数权威。
use super::{graph, TextureResidencyDescriptor, TextureUpdatePlan};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::collections::HashMap;
use std::sync::Arc;

impl TextureUpdatePlan {
    pub(in crate::canvas_wgpu) fn physical_graph_plan(&self) -> &graph::TexturePhysicalGraphPlan {
        &self.physical_graph
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_flags(&self) -> &HashMap<String, u32> {
        &self.normal_moments.flags
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_directory(
        &self,
    ) -> &Arc<[crate::production::MaterialGraphNormalMoment]> {
        &self.normal_moments.directory
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_enabled(&self) -> bool {
        self.normal_moments.enabled
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn encoding_decisions(
        &self,
    ) -> &Arc<[crate::production::TextureEncodingDecision]> {
        &self.encoding_decisions
    }
    /// 未来合法来源的实际尾描述；仅元数据，无raw资源或虚构allocation id。
    pub(in crate::canvas_wgpu) fn residency_directory(&self) -> &Arc<[TextureResidencyDescriptor]> {
        &self.residency_directory
    }

    /// 包含所有未来合法最终来源，包括实际分配复用；missing由材质域解析为全1。
    pub(in crate::canvas_wgpu) fn sampling_metadata(
        &self,
    ) -> &HashMap<String, super::super::TextureSamplingMetadata> {
        &self.sampling_metadata
    }

    /// 同次未来有效final来源；不存在条目表示旧None，不借当前cache补回旧配方。
    pub(in crate::canvas_wgpu) fn mip_provenances(
        &self,
    ) -> &HashMap<String, xor_asset::TextureMipProvenance> {
        &self.mip_provenances
    }

    /// 首创四分配时拆出凭证；重复调用不重复收费或生成第二套bank。
    pub(in crate::canvas_wgpu) fn take_fallback_leases(&mut self) -> Option<[ResourceLease; 4]> {
        if !std::mem::take(&mut self.fallback_needed) {
            return None;
        }
        Some([4, 4, 4, 256].map(|bytes| {
            self.reservation
                .lease(bytes)
                .expect("默认纹理与新增资产已整体准入")
        }))
    }
}
