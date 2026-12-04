//! 主图/AOV共用canonical子绘制clip门；切分Count段后沿原Args，不能借旧Count误画已删项。
use super::{DrawCountRoute, SceneDrawRoutes};
use crate::canvas_wgpu::scene::mesh::{GeometryPageSlot, SceneMesh};
use std::ops::Range;
type Run = (
    usize,
    Range<u32>,
    GeometryPageSlot,
    Option<(DrawCountRoute, usize)>,
);

pub(in crate::canvas_wgpu::scene) fn clip_runs<'a, I>(
    routes: SceneDrawRoutes<'a>,
    mesh: &'a SceneMesh,
    source: I,
    projection: [[f32; 4]; 4],
) -> impl Iterator<Item = Run> + 'a
where
    I: Iterator<Item = Run> + 'a,
{
    ClipRuns {
        routes,
        mesh,
        source,
        clip: super::super::mesh::patch_bounds::ClipContext::new(projection),
        pending: None,
    }
}
struct ClipRuns<'a, I> {
    routes: SceneDrawRoutes<'a>,
    mesh: &'a SceneMesh,
    source: I,
    clip: super::super::mesh::patch_bounds::ClipContext,
    pending: Option<Run>,
}
impl<I: Iterator<Item = Run>> Iterator for ClipRuns<'_, I> {
    type Item = Run;
    fn next(&mut self) -> Option<Run> {
        loop {
            let (_, bins, _, cached) = self.pending.take().or_else(|| self.source.next())?;
            let keep = |bin| {
                self.clip
                    .visible(self.mesh, self.routes.base_batch(self.mesh, bin as usize))
            };
            let mut first = bins.start;
            while first < bins.end && !keep(first) {
                first += 1;
            }
            if first == bins.end {
                continue;
            }
            let mut end = first + 1;
            while end < bins.end && keep(end) {
                end += 1;
            }
            let base = self.routes.base_batch(self.mesh, first as usize);
            let page = self.routes.geometry(self.mesh, first as usize).page;
            if end < bins.end {
                self.pending = Some((base, end..bins.end, page, None));
            }
            // Count缓存只对应完整原段；部分片段采用原固定Args实际offset，不重建Count或新银行。
            let counted = if first == bins.start && end == bins.end {
                cached
            } else {
                None
            };
            return Some((base, first..end, page, counted));
        }
    }
}
