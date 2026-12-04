//! 实际材质容量诊断；采样共享容量在冷提交缓存，稳定帧读取O(1)。
use super::MaterialGpuCache;
use crate::canvas_wgpu::scene::textures::ResidentTextureStats;

impl MaterialGpuCache {
    pub(in crate::canvas_wgpu) fn named_graph(&self) -> Option<(u64, u64, bool)> {
        self.named.as_ref().map(|o| o.graph())
    }
    pub(in crate::canvas_wgpu::scene) fn named_capacity_bytes(&self) -> u64 {
        self.named.as_ref().map_or(0, |o| o.lease.bytes())
    }
    pub(in crate::canvas_wgpu) fn physical_graph_plan(
        &self,
    ) -> &super::super::textures::TexturePhysicalGraphPlan {
        &self.control_physical_graph
    }
    pub(in crate::canvas_wgpu) fn surface_sampling_graph(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphSurfaceSampling]> {
        &self.layers_graph
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_graph_layout(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphNormalMoment]> {
        self.textures.normal_statistics_directory()
    }
    pub(in crate::canvas_wgpu) fn normal_statistics_enabled(&self) -> bool {
        self.textures.normal_statistics_enabled()
    }

    pub(in crate::canvas_wgpu) fn encoding_decisions(
        &self,
    ) -> &std::sync::Arc<[crate::production::TextureEncodingDecision]> {
        self.textures.encoding_decisions()
    }
    pub(in crate::canvas_wgpu::scene) fn resident_stats(&self) -> ResidentTextureStats {
        // 同TextureCache已包含唯一Lightmap owner，不因材质绑定再重复计数。
        let mut stats = self.textures.resident_stats();
        stats.current_capacity_bytes += self.terrain_texture_capacity + self.control_capacity;
        stats.current_asset_capacity_bytes += self.terrain_texture_capacity + self.control_capacity;
        stats.resource_count += self.terrain_texture_count + self.control_count;
        stats.mip_levels += self.terrain_texture_count + self.control_count;
        stats
    }

    pub(in crate::canvas_wgpu::scene) fn resident_texture_count(&self) -> u32 {
        self.textures.resident_count() + self.terrain_texture_count + self.control_count
    }

    pub(in crate::canvas_wgpu::scene) fn rejected_texture_count(&self) -> u32 {
        self.textures.rejected_assets()
    }

    pub(in crate::canvas_wgpu::scene) fn resident_material_count(&self) -> u32 {
        self.materials.len() as u32
    }

    /// 属性降级实际创建的材质Uniform容量；Storage别名已由对象表单独计费。
    pub(in crate::canvas_wgpu::scene) fn uniform_capacity_bytes(&self) -> u64 {
        self.materials
            .values()
            .filter_map(|material| material._uniform.as_ref())
            .map(wgpu::Buffer::size)
            .sum()
    }

    /// 当前已提交真实尾描述；冷语义目录不冒充allocation id或GPU强owner。
    pub(in crate::canvas_wgpu) fn texture_graph_layout(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphTexture]> {
        &self.control_texture_graph
    }

    /// 真实当前Uniform目录的语义版本；不是跨设备allocation身份。
    pub(in crate::canvas_wgpu::scene) fn sampling_layout(&self) -> &std::sync::Arc<[[u32; 72]]> {
        &self.sampling_layout
    }

    pub(in crate::canvas_wgpu::scene) fn specular_layout(&self) -> &std::sync::Arc<[[u32; 32]]> {
        &self.specular_layout
    }
    pub(in crate::canvas_wgpu::scene) fn coating_layout(&self) -> &std::sync::Arc<[[u32; 44]]> {
        &self.coating_layout
    }

    /// 只统计当前BG引用的唯一实际288B采样参数owner，旧读者继续由ledger收费。
    pub(in crate::canvas_wgpu::scene) fn sampling_capacity_bytes(&self) -> u64 {
        self.sampling_capacity + self.terrain_matrix_capacity
    }
}
