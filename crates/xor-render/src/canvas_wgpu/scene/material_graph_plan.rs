//! 冷材质访问目录与生产图热复用；纯计划不发布，不持尚未创建的GPU owner。
use super::{
    mesh::{SceneBatch, SceneMesh},
    SceneRenderer,
};
use crate::production::{MaterialGraphLayout, MaterialGraphTexture, RenderAlphaMode};
use std::{collections::BTreeSet, sync::Arc};
type MaterialSamplingLayouts<'a> = (
    &'a Arc<[[u32; 72]]>,
    &'a Arc<[[u32; 44]]>,
    &'a Arc<[[u32; 32]]>,
    &'a Arc<[crate::production::MaterialGraphSurfaceSampling]>,
);

/// 与真实ShadowMask条件同源；照明/可见层热写不改变这个结构读取上界。
pub(in crate::canvas_wgpu::scene) fn mask_sources(batches: &[SceneBatch]) -> Arc<[Option<String>]> {
    batches
        .iter()
        .filter(|batch| {
            batch.casts_shadow
                && batch.material.surface.alpha_mode == RenderAlphaMode::Mask
                && !batch.indices.is_empty()
        })
        .map(|batch| batch.material.textures.base_color.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .into()
}

impl SceneRenderer {
    /// 物理列来自同次Texture计划；稳态只比较Arc，不重扫payload或重建身份。
    pub(in crate::canvas_wgpu) fn plan_material_physical_graph_layout(
        &self,
        layout: Arc<MaterialGraphLayout>,
        physical: &super::textures::TexturePhysicalGraphPlan,
    ) -> Arc<MaterialGraphLayout> {
        if Arc::ptr_eq(&layout.texture_root_slots, &physical.logical_root_slots)
            && Arc::ptr_eq(
                &layout.texture_allocation_ids,
                &physical.root_allocation_ids,
            )
            && Arc::ptr_eq(
                &layout.texture_upload_roots,
                &physical.new_upload_root_slots,
            )
        {
            return layout;
        }
        Arc::new(MaterialGraphLayout {
            texture_root_slots: physical.logical_root_slots.clone(),
            texture_allocation_ids: physical.root_allocation_ids.clone(),
            texture_upload_roots: physical.new_upload_root_slots.clone(),
            ..(*layout).clone()
        })
    }

    pub(in crate::canvas_wgpu) fn current_texture_physical_graph_plan(
        &self,
    ) -> &super::textures::TexturePhysicalGraphPlan {
        self.materials
            .as_ref()
            .expect("当前材质bank已获准")
            .physical_graph_plan()
    }
    /// 纹理、采样和Mask来源目录同版时O(1)借旧图；新目录只在整帧commit采纳。
    pub(in crate::canvas_wgpu::scene) fn plan_material_graph_layout(
        &self,
        textures: &Arc<[MaterialGraphTexture]>,
        sampling: MaterialSamplingLayouts<'_>,
        mesh: &SceneMesh,
    ) -> Arc<MaterialGraphLayout> {
        let statistics = self
            .materials
            .as_ref()
            .map(|m| m.normal_statistics_graph_layout().clone())
            .unwrap_or_default();
        self.plan_material_graph_layout_with_statistics(
            textures,
            sampling,
            mesh,
            &statistics,
            self.materials
                .as_ref()
                .is_some_and(|m| m.normal_statistics_enabled()),
        )
    }
    pub(in crate::canvas_wgpu::scene) fn plan_material_graph_layout_with_statistics(
        &self,
        textures: &Arc<[MaterialGraphTexture]>,
        sampling: MaterialSamplingLayouts<'_>,
        mesh: &SceneMesh,
        statistics: &Arc<[crate::production::MaterialGraphNormalMoment]>,
        enabled: bool,
    ) -> Arc<MaterialGraphLayout> {
        plan_layout(
            &self.material_graph_layout,
            textures,
            sampling,
            &mesh.material_graph_mask_sources,
            statistics,
            enabled,
        )
    }

    /// 无新资产计划时只借已提交实际TextureCache，不推导未来资源存在。
    pub(in crate::canvas_wgpu) fn current_texture_graph_layout(
        &self,
    ) -> &Arc<[MaterialGraphTexture]> {
        self.materials
            .as_ref()
            .expect("无未来纹理计划时必须已有获准材质cache")
            .texture_graph_layout()
    }
}

fn plan_layout(
    current: &Arc<MaterialGraphLayout>,
    textures: &Arc<[MaterialGraphTexture]>,
    sampling: MaterialSamplingLayouts<'_>,
    mask: &Arc<[Option<String>]>,
    statistics: &Arc<[crate::production::MaterialGraphNormalMoment]>,
    enabled: bool,
) -> Arc<MaterialGraphLayout> {
    let (sampling, coating, specular, surface) = sampling;
    if current.fallback_bank
        && current.normal_statistics_bank == enabled
        && Arc::ptr_eq(&current.normal_statistics, statistics)
        && Arc::ptr_eq(&current.textures, textures)
        && Arc::ptr_eq(&current.sampling, sampling)
        && Arc::ptr_eq(&current.coating_sampling, coating)
        && Arc::ptr_eq(&current.specular_sampling, specular)
        && Arc::ptr_eq(&current.surface_sampling, surface)
        && Arc::ptr_eq(&current.mask_sources, mask)
    {
        return current.clone();
    }
    Arc::new(MaterialGraphLayout {
        normal_statistics: statistics.clone(),
        normal_statistics_bank: enabled,
        textures: textures.clone(),
        sampling: sampling.clone(),
        coating_sampling: coating.clone(),
        specular_sampling: specular.clone(),
        surface_sampling: surface.clone(),
        mask_sources: mask.clone(),
        fallback_bank: true,
        ..Default::default()
    })
}

/// 未来/当前bank仍属于同一次物理准入，不用内容hash冒充allocation。
pub(in crate::canvas_wgpu) fn with_named(
    layout: Arc<MaterialGraphLayout>,
    named: Option<(u64, u64, bool)>,
) -> Arc<MaterialGraphLayout> {
    if layout.named_parameters == named {
        return layout;
    }
    let mut next = (*layout).clone();
    next.named_parameters = named;
    Arc::new(next)
}

#[cfg(test)]
mod tests;
