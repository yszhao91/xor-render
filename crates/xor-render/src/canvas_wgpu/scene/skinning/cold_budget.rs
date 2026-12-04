//! 新动态冷载荷沿原几何准备额度提前限额；不把GPU账本数值当CPU RSS。
use super::{budget::invalid, catalog::SkinningSources};
use crate::canvas_wgpu::{CanvasRenderError, scene::mesh::GeometryCpuPage};
pub(super) fn check_bind(
    source: &xor_asset::ModelDynamicScene,
    limit: u64,
) -> Result<(), CanvasRenderError> {
    let rows = source
        .skins
        .iter()
        .try_fold(source.nodes.len() as u64, |n, skin| {
            n.checked_add(skin.joints.len() as u64)
        })
        .ok_or_else(|| invalid("bind节点/joint工作容量溢出"))?;
    let rows = source
        .nodes
        .iter()
        .try_fold(rows, |n, node| {
            n.checked_add(node.morph_weights.len().div_ceil(16) as u64)
        })
        .ok_or_else(|| invalid("bind权重palette工作容量溢出"))?;
    // f64 globals/banks与f32派生Vec/Arc同时存在，权重块、偏移/嵌套目录联合计费。
    let weights = weight_count(source)?;
    let peak = rows
        .checked_mul(256)
        .and_then(|v| weights.checked_mul(8).and_then(|b| v.checked_add(b)))
        .and_then(|v| v.checked_add((source.nodes.len() as u64).checked_mul(96)?))
        .and_then(|v| v.checked_add((source.skins.len() as u64).checked_mul(32)?))
        .ok_or_else(|| invalid("bind准备峰值溢出"))?;
    if peak > limit {
        return Err(invalid("bind派生超过原几何准备额度"));
    }
    Ok(())
}
impl SkinningSources {
    pub(in crate::canvas_wgpu::scene) fn cold_page_bytes(
        &self,
        pages: &[GeometryCpuPage],
        page_bytes: u64,
        limit: u64,
    ) -> Result<u64, CanvasRenderError> {
        let rows = pages
            .iter()
            .filter_map(|p| p.source_vertices.as_ref())
            .try_fold(0u64, |n, ids| {
                let count = ids
                    .iter()
                    .filter(|id| self.actors.iter().any(|a| a.vertices.contains(id)))
                    .count() as u64;
                n.checked_add(count)
            })
            .ok_or_else(|| invalid("动态物理影响数量溢出"))?;
        let retained = self.retained_actor_bytes()?;
        let logical = rows
            .checked_mul(64)
            .and_then(|b| b.checked_add(retained))
            .ok_or_else(|| invalid("动态冷行容量溢出"))?;
        // Vec转Arc可短暂共存，不能只按最终64B/row假报冷峰值。
        let peak = logical
            .checked_add(
                rows.checked_mul(64)
                    .ok_or_else(|| invalid("动态冷峰值溢出"))?,
            )
            .and_then(|b| b.checked_add(page_bytes))
            .ok_or_else(|| invalid("动态冷联合峰值溢出"))?;
        if peak > limit {
            return Err(invalid("动态冷页/影响准备超过原几何额度"));
        }
        Ok(logical)
    }
    pub(super) fn retained_actor_bytes(&self) -> Result<u64, CanvasRenderError> {
        self.actors
            .iter()
            .try_fold(0u64, |n, a| {
                n.checked_add((a.bind.palette.len() as u64).checked_mul(64)?)?
                    .checked_add((a.bind.skin_offsets.len() as u64).checked_mul(4)?)?
                    .checked_add((a.bind.weight_offsets.len() as u64).checked_mul(4)?)?
                    .checked_add(
                        (a.bind.morph_weights.len() as u64)
                            .checked_mul(core::mem::size_of::<Vec<f32>>() as u64)?,
                    )?
                    .checked_add(
                        a.bind.morph_weights.iter().try_fold(0u64, |n, w| {
                            n.checked_add((w.len() as u64).checked_mul(4)?)
                        })?,
                    )?
                    .checked_add(a.morph.data.as_ref().map_or(0, |d| d.len() as u64 * 4))?
                    .checked_add(
                        (a.morph.headers.len() as u64)
                            .checked_mul(4 + 2 * core::mem::size_of::<Vec<f32>>() as u64)?,
                    )?
                    .checked_add(
                        a.morph
                            .bounds
                            .iter()
                            .map(|b| b.len() as u64 * 28)
                            .sum::<u64>(),
                    )
            })
            .ok_or_else(|| invalid("动态冷palette容量溢出"))
    }
}

fn weight_count(source: &xor_asset::ModelDynamicScene) -> Result<u64, CanvasRenderError> {
    source
        .nodes
        .iter()
        .try_fold(0u64, |n, node| {
            n.checked_add(node.morph_weights.len() as u64)
        })
        .ok_or_else(|| invalid("morph权重数量溢出"))
}
/// 派生时Vec和Arc可同时存在，嵌套权重/偏移不能伪称已包含在palette字节内。
pub(super) fn pose_working_bytes(
    rows: u64,
    source: &xor_asset::ModelDynamicScene,
) -> Result<u64, CanvasRenderError> {
    rows.checked_mul(128)
        .and_then(|n| {
            n.checked_add(
                (source.nodes.len() as u64)
                    .checked_mul(8 + 2 * core::mem::size_of::<Vec<f32>>() as u64)?,
            )
        })
        .and_then(|n| n.checked_add((source.skins.len() as u64).checked_mul(8)?))
        .and_then(|n| n.checked_add(weight_count(source).ok()?.checked_mul(4)?))
        .ok_or_else(|| invalid("姿态派生联合工作容量溢出"))
}
