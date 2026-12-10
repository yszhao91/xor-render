//! 冷批次与实例区间；逻辑primitive在同一批身份中保持。
use super::draw_domain::SceneDrawDomain;
use crate::production::ResolvedRenderMaterial;
use std::ops::Range;
#[derive(Debug, Clone)]
pub(in crate::canvas_wgpu::scene) struct SceneBatch {
    pub(in crate::canvas_wgpu::scene) primitive: crate::production::RenderPrimitiveBinding,
    /// 同成功地形源的子绘制局部边界；与view LOD开关无关，现TRS由实例真值消费。
    pub(in crate::canvas_wgpu::scene) terrain_patch_bounds: Option<super::super::bounds::SceneAabb>,
    /// CPU来源随base_batch传到所有物理页片段；不增加GPU目录或对象层位。
    pub(in crate::canvas_wgpu::scene) draw_domain: SceneDrawDomain,
    pub(in crate::canvas_wgpu::scene) wind_recipe: Option<u32>,
    pub(in crate::canvas_wgpu::scene) indices: Range<u32>,
    pub(in crate::canvas_wgpu::scene) edge_indices: Range<u32>,
    /// 所有边均为常量法线平面三角边时，使用像素中心的owner平面深度。
    pub(in crate::canvas_wgpu::scene) owner_edge_depth: bool,
    pub(in crate::canvas_wgpu::scene) instances: Range<u32>,
    pub(in crate::canvas_wgpu::scene) material_key: super::super::materials::MaterialBindingKey,
    pub(in crate::canvas_wgpu::scene) material: ResolvedRenderMaterial,
    /// 原始mesh度量；冷subset与每次future TRS合成，None不猜I。
    pub(in crate::canvas_wgpu::scene) volume_transform: Option<xor_asset::ModelVolumeTransform>,
    pub(in crate::canvas_wgpu::scene) casts_shadow: bool,
    /// 代理与fine分批；直接工具/Shadow永远不画proxy。
    pub(in crate::canvas_wgpu::scene) hlod_proxy: bool,
    /// 决定正面绕序，与几何共享身份分离。
    pub(in crate::canvas_wgpu::scene) mirrored: bool,
    pub(in crate::canvas_wgpu::scene) double_sided: bool,
    pub(in crate::canvas_wgpu::scene) always_shaded: bool,
}

impl SceneBatch {
    /// 冷MaterialSignature保证全批参数行同类；声明变化在原兼容门转Full。
    pub(in crate::canvas_wgpu::scene) fn default_optics(&self) -> bool {
        !self.material.declares_specular_extension()
    }
}

/// 边线不写深度时必须保留来源覆盖顺序；只引用主实例流，不复制 GPU 对象。
pub(in crate::canvas_wgpu::scene) struct SceneEdgeBatch {
    pub(in crate::canvas_wgpu::scene) batch: usize,
    pub(in crate::canvas_wgpu::scene) instances: Range<u32>,
}
