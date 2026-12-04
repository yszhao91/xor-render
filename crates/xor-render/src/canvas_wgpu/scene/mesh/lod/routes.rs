//! 与实际 32B GPU 目录约定一致的纯路由计划；候选扩张不扩张来源身份。
use super::geometry::LodSubmeshGeometry;
use crate::production::RenderMeshLodValidationError as Error;
use std::ops::Range;

pub(in crate::canvas_wgpu::scene) struct LodSourceBatch {
    pub(in crate::canvas_wgpu::scene) source_draws: Range<u32>,
    /// 同一来源 batch 的同槽各层几何；首项必须为原网格几何。
    pub(in crate::canvas_wgpu::scene) levels: Vec<LodSubmeshGeometry>,
}

pub(in crate::canvas_wgpu::scene) struct LodRouteCatalogPlan {
    pub(in crate::canvas_wgpu::scene) rows: Vec<[u32; 8]>,
    pub(in crate::canvas_wgpu::scene) candidate_count: u32,
    pub(in crate::canvas_wgpu::scene) source_count: u32,
}

impl LodRouteCatalogPlan {
    /// row ABI: candidate first/end、tri first/count、edge first/count、source first/level。
    /// 此数据仍须 GPU 根据实际逐 view selectedLevel 过滤，CPU 不替代该选择。
    pub(in crate::canvas_wgpu::scene) fn new(
        source_count: u64,
        index_count: u64,
        batches: &[LodSourceBatch],
    ) -> Result<Self, Error> {
        let source_count = u32::try_from(source_count).map_err(|_| Error::CapacityExceeded)?;
        let index_count = u32::try_from(index_count).map_err(|_| Error::CapacityExceeded)?;
        let mut rows = Vec::new();
        let mut candidate = 0_u32;
        let mut previous = 0;
        for batch in batches {
            if batch.source_draws.start < previous
                || batch.source_draws.start > batch.source_draws.end
                || batch.source_draws.end > source_count
                || batch.levels.is_empty()
            {
                return Err(Error::InvalidRoute);
            }
            previous = batch.source_draws.end;
            let count = batch.source_draws.end - batch.source_draws.start;
            let material_slot = batch.levels[0].material_slot;
            for (level, geometry) in batch.levels.iter().enumerate() {
                if geometry.triangles.start > geometry.triangles.end
                    || geometry.triangles.end > index_count
                    || geometry.edges.start > geometry.edges.end
                    || geometry.edges.end > index_count
                    || geometry.material_slot != material_slot
                    || !(geometry.triangles.end - geometry.triangles.start).is_multiple_of(3)
                    || !(geometry.edges.end - geometry.edges.start).is_multiple_of(2)
                {
                    return Err(Error::InvalidRoute);
                }
                let next = candidate
                    .checked_add(count)
                    .ok_or(Error::CapacityExceeded)?;
                let level = u32::try_from(level).map_err(|_| Error::CapacityExceeded)?;
                rows.push([
                    candidate,
                    next,
                    geometry.triangles.start,
                    geometry.triangles.end - geometry.triangles.start,
                    geometry.edges.start,
                    geometry.edges.end - geometry.edges.start,
                    batch.source_draws.start,
                    level,
                ]);
                u32::try_from(rows.len()).map_err(|_| Error::CapacityExceeded)?;
                candidate = next;
            }
        }
        Ok(Self {
            rows,
            candidate_count: candidate,
            source_count,
        })
    }
}
