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
) -> ClipRuns<'a, I>
where
    I: Iterator<Item = Run> + 'a,
{
    let clip = super::super::mesh::patch_bounds::ClipContext::new(projection);
    #[cfg(debug_assertions)]
    observe(mesh, routes, &clip);
    ClipRuns {
        routes,
        mesh,
        source,
        clip,
        pending: None,
        spatial: false,
    }
}
pub(in crate::canvas_wgpu::scene) struct ClipRuns<'a, I> {
    spatial: bool,
    routes: SceneDrawRoutes<'a>,
    mesh: &'a SceneMesh,
    source: I,
    clip: super::super::mesh::patch_bounds::ClipContext,
    pending: Option<Run>,
}
impl<I> ClipRuns<'_, I> {
    /// 仅对已提交同视图 GPU 子块筛选和压缩计数的 LOD 段保留完整地址。
    pub(in crate::canvas_wgpu::scene) fn spatial(mut self, enabled: bool) -> Self {
        self.spatial = enabled && matches!(self.routes, SceneDrawRoutes::Lod(_, true));
        self
    }
}
impl<I: Iterator<Item = Run>> Iterator for ClipRuns<'_, I> {
    type Item = Run;
    fn next(&mut self) -> Option<Run> {
        loop {
            let (owner, bins, original_page, cached) =
                self.pending.take().or_else(|| self.source.next())?;
            // 非地形片段仍须走原来的动态包围盒。只在完整兼容段内消费 GPU 的压缩结果。
            if self.spatial
                && cached.is_some()
                && bins.len() > 1
                && self.mesh.batches[owner].terrain_patch_bounds.is_some()
                && bins.clone().all(|i| {
                    self.mesh.lod.bins[i as usize]
                        .terrain_choice_offset()
                        .is_some()
                })
            {
                return Some((owner, bins, original_page, cached));
            }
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

// 只在独立诊断程序记录首个真实视图。LOD 可为同一基础批次列出多条候选，必须先去重。
// 这是进入命令编码的包围体筛选，不代表通过深度测试的片元数。
#[cfg(debug_assertions)]
fn observe(
    mesh: &SceneMesh,
    routes: SceneDrawRoutes<'_>,
    clip: &super::super::mesh::patch_bounds::ClipContext,
) {
    static FIRST: std::sync::Once = std::sync::Once::new();
    if mesh.terrain.rows.is_empty() {
        return;
    }
    FIRST.call_once(|| {
        if std::env::var_os("XOR_RENDER_SURFACE_COST").is_none() {
            return;
        }
        let mut seen = std::collections::HashSet::new();
        let mut total = [0usize; 3];
        let mut kept = [0usize; 3];
        for i in 0..routes.count(mesh) {
            let base = routes.base_batch(mesh, i);
            if !seen.insert(base) {
                continue;
            }
            let batch = &mesh.batches[base];
            let group = if batch.terrain_patch_bounds.is_some() {
                0
            } else if batch.wind_recipe.is_some() {
                1
            } else {
                2
            };
            total[group] += 1;
            kept[group] += usize::from(clip.visible(mesh, base));
        }
        eprintln!(
            "[ViewClip] patches={}/{} wind={}/{} other={}/{}",
            kept[0], total[0], kept[1], total[1], kept[2], total[2]
        );
    });
}
