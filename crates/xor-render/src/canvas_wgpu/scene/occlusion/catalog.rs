//! 结构变化时有界选择真实mesh实例；不以AABB、历史深度或CPU可见性模拟充当遮挡体。
use super::{error::checked_buffer, OcclusionProducerError};
use crate::canvas_wgpu::scene::mesh::GeometryPageSlot;
use crate::canvas_wgpu::scene::mesh::SceneMesh;
use crate::canvas_wgpu::scene::resources::geometry_pages::GeometryPageCapacity;
use crate::production::RenderAlphaMode;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SeedCandidate {
    pub(super) draw_ref: u32,
    pub(super) bin: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SeedBin {
    pub(super) source_first: u32,
    pub(super) source_count: u32,
    pub(super) first_index: u32,
    pub(super) index_count: u32,
    pub(super) output_first: u32,
    pub(super) mirrored: u32,
    pub(super) double_sided: u32,
    pub(super) reserved: u32,
}

pub(super) struct SeedCatalogPlan {
    pub(super) revision: u64,
    pub(super) candidates: Vec<SeedCandidate>,
    pub(super) bins: Vec<SeedBin>,
    pub(super) bytes: [u64; 6],
    pub(super) stride: u64,
    pub(super) dispatch: [u32; 2],
    pub(super) selected_indices: u64,
    /// 页号只在本目录版本内解释，不能挤占GPU reserved的canonical owner地址。
    pub(super) pages: Vec<GeometryPageSlot>,
    /// 与物理seed bin同序，最多64项；不复制整个大场景的容量目录。
    pub(super) page_capacities: Vec<GeometryPageCapacity>,
    pub(super) has_aliases: bool,
}

impl SeedCatalogPlan {
    pub(super) fn new(
        l: &wgpu::Limits,
        mesh: &SceneMesh,
        revision: u64,
        capacities: &[GeometryPageCapacity],
    ) -> Result<Self, OcclusionProducerError> {
        let mut result = Self {
            revision,
            candidates: Vec::new(),
            bins: Vec::new(),
            bytes: [0; 6],
            stride: u64::from(l.min_uniform_buffer_offset_alignment).max(16),
            dispatch: [1, 1],
            selected_indices: 0,
            pages: Vec::new(),
            page_capacities: Vec::new(),
            has_aliases: false,
        };
        if mesh.base_fragments.len() != mesh.batches.len() {
            return Err(OcclusionProducerError::InvalidInput(
                "seed缺少同版本物理片段目录",
            ));
        }
        for (owner, batch) in mesh.batches.iter().enumerate() {
            if result.candidates.len() == super::MAX_SEED_INSTANCES {
                break;
            }
            let count = batch
                .indices
                .end
                .checked_sub(batch.indices.start)
                .ok_or(OcclusionProducerError::InvalidInput("seed几何范围反向"))?;
            if batch.draw_domain == super::super::mesh::SceneDrawDomain::VisualFeedback
                || count == 0
                || u64::from(count) > super::MAX_SEED_INDICES
                || count % 3 != 0
                || batch.material.surface.alpha_mode != RenderAlphaMode::Opaque
                || batch.material_key.glass()
                // 解析Wind未在旧M1 seed VS消费，不得把未变形深度当真实遮挡。
                || batch.wind_recipe.is_some()
            {
                continue;
            }
            if batch.indices.end as usize > mesh.indices.len()
                || batch.instances.start > batch.instances.end
                || batch.instances.end as usize > mesh.instances.len()
                || mesh.instance_objects.len() != mesh.instances.len()
            {
                return Err(OcclusionProducerError::InvalidInput(
                    "seed来源不属于当前实际mesh",
                ));
            }
            // 一个逻辑owner的全部物理片段必须共同准入，不截取部分几何做遮挡体。
            let span = mesh.base_fragments[owner].clone();
            let fragments = mesh
                .base_bins
                .get(span.start as usize..span.end as usize)
                .ok_or(OcclusionProducerError::InvalidInput("seed物理片段范围无效"))?;
            if fragments.is_empty() || result.bins.len() + fragments.len() > super::MAX_SEED_BINS {
                continue;
            }
            let mut covered = 0u32;
            for fragment in fragments {
                let geometry = &fragment.geometry;
                let extent = mesh
                    .page_extents
                    .get(geometry.page.0 as usize)
                    .ok_or(OcclusionProducerError::InvalidInput("seed几何页不存在"))?;
                if fragment.base_batch as usize != owner
                    || geometry.triangles.start > geometry.triangles.end
                    || geometry.triangles.end > extent.indices
                    || (geometry.triangles.end - geometry.triangles.start) % 3 != 0
                {
                    return Err(OcclusionProducerError::InvalidInput(
                        "seed片段不属于完整逻辑owner",
                    ));
                }
                covered = covered
                    .checked_add(geometry.triangles.end - geometry.triangles.start)
                    .ok_or(OcclusionProducerError::CapacityOverflow)?;
            }
            if covered != count {
                return Err(OcclusionProducerError::InvalidInput(
                    "seed分页未覆盖完整逻辑几何",
                ));
            }
            // HLOD cut替代fine或proxy时二者都不认证独立种子；重建期间也不读旧覆盖。
            if batch.instances.clone().any(|draw| {
                mesh.instance_objects[draw as usize]
                    .as_deref()
                    .is_some_and(|id| mesh.hlod.role(id) != 0)
            }) {
                continue;
            }
            // 多层LOD的base不保证与当前选层相同覆盖，整个seed批保守排除。
            if batch.instances.clone().any(|draw| {
                mesh.lod
                    .sources
                    .get(draw as usize)
                    .is_some_and(|source| source.levels[1] > 1)
            }) {
                continue;
            }
            // 动态物体保守排除独立HZB遮挡种子，不用rest目录冒充变形遮挡体。
            if batch.instances.clone().any(|draw| {
                mesh.instance_objects[draw as usize]
                    .as_deref()
                    .is_some_and(|id| mesh.skinning.by_id.contains_key(id))
            }) {
                continue;
            }
            let first = result.candidates.len() as u32;
            let bin = result.bins.len() as u32;
            for draw in batch.instances.clone() {
                if result.candidates.len() == super::MAX_SEED_INSTANCES
                    || result.selected_indices + u64::from(count) > super::MAX_SEED_INDICES
                {
                    break;
                }
                if mesh.instance_objects[draw as usize].is_none() {
                    continue;
                }
                result.candidates.push(SeedCandidate {
                    draw_ref: draw,
                    bin,
                });
                result.selected_indices += u64::from(count);
            }
            let instances = result.candidates.len() as u32 - first;
            if instances != 0 {
                for fragment in fragments {
                    let geometry = &fragment.geometry;
                    result.bins.push(SeedBin {
                        source_first: first,
                        source_count: instances,
                        first_index: geometry.triangles.start,
                        index_count: geometry.triangles.end - geometry.triangles.start,
                        output_first: first,
                        mirrored: u32::from(batch.mirrored),
                        double_sided: u32::from(batch.double_sided),
                        // 每个source仅筛选到首canonical bin，其余Args在真实finalize中共享count。
                        reserved: bin,
                    });
                    result.pages.push(geometry.page);
                    result
                        .page_capacities
                        .push(*capacities.get(geometry.page.0 as usize).ok_or(
                            OcclusionProducerError::InvalidInput("seed缺少获准实际页容量"),
                        )?);
                }
                result.has_aliases |= fragments.len() > 1;
            }
        }
        if result.candidates.is_empty() {
            return Ok(result);
        }
        let n = result.candidates.len() as u64;
        let bins = result.bins.len() as u64;
        result.bytes = [8 * n, 32 * bins, 4 * n, 20 * bins, result.stride * bins, 16];
        for (index, bytes) in result.bytes.iter().copied().enumerate() {
            checked_buffer(l, "HZB seed目录/输出", bytes, index < 4)?;
        }
        if result.bytes[4] > u64::from(u32::MAX) {
            return Err(OcclusionProducerError::CapacityOverflow);
        }
        let groups = (n as u32).div_ceil(64);
        let x = groups.min(l.max_compute_workgroups_per_dimension).max(1);
        let y = groups.div_ceil(x);
        if y > l.max_compute_workgroups_per_dimension {
            return Err(OcclusionProducerError::InvalidInput(
                "seed分派超出实际Device两轴范围",
            ));
        }
        result.dispatch = [x, y];
        Ok(result)
    }
}
