//! 只标记有机会获益的不透明实例。可见性结果和实时投影完全由原参数生成阶段处理。
use super::super::super::mesh::{SceneDrawDomain, SceneMesh};
use crate::production::RenderAlphaMode;

/// 选取候选数量最大的连续合格段。目录字节和扫描级数不变，起点写入相机保留 lane。
pub(super) fn select(mesh: &SceneMesh, bins: u32, limit: u32) -> std::ops::Range<u32> {
    let available = limit.min(u32::MAX / 64).saturating_sub(bins.div_ceil(64));
    if available == 0
        || !mesh.hlod.groups.is_empty()
        || !mesh.skinning.actors.is_empty()
        || !mesh.dynamic_draw_bounds.is_empty()
        || !mesh.wind_recipes.is_empty()
        || (cfg!(debug_assertions) && std::env::var_os("XOR_RENDER_SOURCE_ORDER").is_some())
    {
        return 0..0;
    }
    let (mut best, mut score) = (0..0, 0usize);
    let (mut start, mut count) = (0, 0usize);
    for (index, bin) in mesh.base_bins.iter().enumerate() {
        let end = index as u32 + 1;
        let owner = bin.base_batch as usize;
        let b = &mesh.batches[owner];
        if b.instances.len() >= 128
            && mesh.base_fragments[owner].len() == 1
            && !bin.geometry.triangles.is_empty()
            && !b.hlod_proxy
            && b.primitive.is_surface()
            && b.draw_domain == SceneDrawDomain::Scene
            && b.material.surface.alpha_mode == RenderAlphaMode::Opaque
            && b.material.surface.mask_coverage != xor_asset::MaterialMaskCoverage::AreaHash
            && b.material_key.program_digest().is_none()
            && b.material_key.control_key().is_none()
            && !b.material_key.glass()
            && b.default_optics()
            && b.terrain_patch_bounds.is_none()
            && b.wind_recipe.is_none()
        {
            count += b.instances.len();
            if end - start > available {
                let old = mesh.base_bins[start as usize].base_batch as usize;
                count -= mesh.batches[old].instances.len();
                start += 1;
            }
            if count > score {
                best = start..end;
                score = count;
            }
        } else {
            count = 0;
            start = end;
        }
    }
    best
}
