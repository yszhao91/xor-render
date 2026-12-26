//! 两类阴影共用原physical bin目录；获准时借冷run，降级时保逐bin原顺序。
use super::mesh::{GeometryDrawAddress, SceneMesh};
use crate::production::RenderAlphaMode;
use std::ops::Range;

pub(super) struct ShadowDrawRoute<'a> {
    pub(super) bins: Range<u32>,
    pub(super) base_batch: usize,
    pub(super) geometry: &'a GeometryDrawAddress,
}

pub(super) struct ShadowDrawRoutes<'a> {
    mesh: &'a SceneMesh,
    grouped: bool,
    next: usize,
}

impl<'a> ShadowDrawRoutes<'a> {
    /// 原light/slice矩阵只约束当前Raster，不借主相机visible或LOD选集。
    pub(super) fn for_light(
        mesh: &'a SceneMesh,
        grouped: bool,
        projection: Option<[[f32; 4]; 4]>,
    ) -> FilteredShadowRoutes<'a> {
        FilteredShadowRoutes {
            source: Self::new(mesh, grouped),
            clip: projection.map(super::mesh::patch_bounds::ClipContext::new),
            pending: None,
        }
    }
    /// grouped仅来自实际同帧caster owner及已冻结GlobalFirstInstance准入。
    pub(super) fn new(mesh: &'a SceneMesh, grouped: bool) -> Self {
        Self {
            mesh,
            grouped,
            next: 0,
        }
    }
}

pub(super) struct FilteredShadowRoutes<'a> {
    source: ShadowDrawRoutes<'a>,
    clip: Option<super::mesh::patch_bounds::ClipContext>,
    pending: Option<ShadowDrawRoute<'a>>,
}
impl FilteredShadowRoutes<'_> {
    pub(super) fn clip_rect(&mut self, ndc: [f64; 4]) {
        if let Some(clip) = &mut self.clip {
            clip.restrict(ndc);
        }
    }
}
impl<'a> Iterator for FilteredShadowRoutes<'a> {
    type Item = ShadowDrawRoute<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let route = self.pending.take().or_else(|| self.source.next())?;
            let mesh = self.source.mesh;
            let keep = |bin: u32| {
                self.clip.as_ref().is_none_or(|clip| {
                    clip.visible(mesh, mesh.base_bins[bin as usize].base_batch as usize)
                })
            };
            let mut first = route.bins.start;
            while first < route.bins.end && !keep(first) {
                first += 1;
            }
            if first == route.bins.end {
                continue;
            }
            let mut end = first + 1;
            while end < route.bins.end && keep(end) {
                end += 1;
            }
            if end < route.bins.end {
                self.pending = Some(ShadowDrawRoute {
                    bins: end..route.bins.end,
                    base_batch: route.base_batch,
                    geometry: route.geometry,
                });
            }
            let bin = &mesh.base_bins[first as usize];
            return Some(ShadowDrawRoute {
                bins: first..end,
                base_batch: bin.base_batch as usize,
                geometry: &bin.geometry,
            });
        }
    }
}

impl<'a> Iterator for ShadowDrawRoutes<'a> {
    type Item = ShadowDrawRoute<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.grouped {
            let run = self.mesh.indirect_runs.shadows.get(self.next)?;
            self.next += 1;
            let first = &self.mesh.base_bins[run.bins.start as usize];
            debug_assert_eq!(first.geometry.page, run.page);
            return Some(ShadowDrawRoute {
                bins: run.bins.clone(),
                base_batch: run.base_batch as usize,
                geometry: &first.geometry,
            });
        }
        while let Some(bin) = self.mesh.base_bins.get(self.next) {
            let index = self.next as u32;
            self.next += 1;
            let batch = &self.mesh.batches[bin.base_batch as usize];
            if batch.casts_shadow
                && batch.material.surface.alpha_mode != RenderAlphaMode::Blend
                && !bin.geometry.triangles.is_empty()
            {
                return Some(ShadowDrawRoute {
                    bins: index..index + 1,
                    base_batch: bin.base_batch as usize,
                    geometry: &bin.geometry,
                });
            }
        }
        None
    }
}
