//! 当前owner的实际分配统计；绑定/View/上传别名不增加current容量。
use super::super::{resident::ResidentTextureStats, TextureCache};

impl TextureCache {
    pub(in crate::canvas_wgpu) fn physical_graph_plan(
        &self,
    ) -> &super::graph::TexturePhysicalGraphPlan {
        &self.physical_graph
    }
    pub(in crate::canvas_wgpu) fn encoding_decisions(
        &self,
    ) -> &std::sync::Arc<[crate::production::TextureEncodingDecision]> {
        &self.encoding_decisions
    }
    pub(in crate::canvas_wgpu::scene) fn resident_stats(&self) -> ResidentTextureStats {
        let mut stats = self.stats;
        stats.current_capacity_bytes += self.lightmaps.capacity_bytes;
        stats.current_asset_capacity_bytes += self.lightmaps.capacity_bytes;
        stats.resource_count += self.lightmaps.resource_count;
        stats.mip_levels += self.lightmaps.resource_count;
        stats
    }

    /// 只重算材质纹理/bank/法线矩；Lightmap在resident_stats读取时聚合。
    /// 只在bank初始化/资产提交后扫描实际owner，稳定诊断只读取缓存计数。
    pub(in crate::canvas_wgpu::scene::textures) fn refresh_stats(&mut self) {
        self.physical_graph = super::graph::current(&self.residency_directory, &self.textures);
        // 逻辑别名、View和上传日志共用同allocation；物理容量和资源数只计一次。
        let bank = [
            &self.white_srgb,
            &self.white_linear,
            &self.flat_normal,
            &self.missing,
        ];
        let mut fallback_capacity_bytes = bank
            .iter()
            .map(|texture| texture.lease.bytes())
            .sum::<u64>();
        let mut current_asset_capacity_bytes = 0_u64;
        let mut mip_levels = 4_u32;
        let mut resource_count = 4_u32;
        let mut physical = std::collections::HashSet::new();
        for texture in self.textures.values() {
            if !physical.insert(texture.lease.allocation_identity()) {
                continue;
            }
            current_asset_capacity_bytes = current_asset_capacity_bytes
                .checked_add(texture.lease.bytes())
                .expect("当前费用是整体准入活费用的子集");
            resource_count = resource_count
                .checked_add(1)
                .expect("分配计数已经纯计划校验");
            mip_levels = mip_levels
                .checked_add(texture.texture.mip_level_count())
                .expect("mip计数已经纯计划校验");
        }
        if let Some(bank) = &self.normal_moments.bank {
            fallback_capacity_bytes += bank.planes.iter().map(|p| p.lease.bytes()).sum::<u64>();
            resource_count += 2;
            mip_levels += 2;
        }
        for pair in self.normal_moments.pairs.values() {
            for plane in &pair.planes {
                current_asset_capacity_bytes = current_asset_capacity_bytes
                    .checked_add(plane.lease.bytes())
                    .expect("统计与作者整体费用已准入");
                resource_count = resource_count.checked_add(1).expect("统计计数已预检");
                mip_levels = mip_levels
                    .checked_add(plane.texture.mip_level_count())
                    .expect("统计mip计数已预检");
            }
        }
        self.stats = ResidentTextureStats {
            current_capacity_bytes: fallback_capacity_bytes
                .checked_add(current_asset_capacity_bytes)
                .expect("当前完整费用经过整体准入"),
            fallback_capacity_bytes,
            current_asset_capacity_bytes,
            resource_count,
            mip_levels,
        };
    }

    /// 既有资产计数不包含bank，保持公开诊断兼容。
    pub(in crate::canvas_wgpu::scene) fn resident_count(&self) -> u32 {
        self.textures.len() as u32 + self.lightmaps.resource_count
    }
    pub(in crate::canvas_wgpu::scene) fn rejected_assets(&self) -> u32 {
        self.rejected_assets
    }
}
