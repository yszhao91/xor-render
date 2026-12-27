//! 实际主图路由目录；粗层候选映射回原材质批次，原source身份和VS入口保持。
use super::draw_count::DrawCountRoute;
use super::{
    mesh::{GeometryDrawAddress, RouteRuns, SceneMesh},
    visibility::{lod::LodVisibility, VisibilityScene},
    SceneRenderer,
};
use crate::canvas::RenderCanvasProfile;
use crate::production::RenderWorkStats;
mod bindings;
pub(super) use bindings::RasterBindings;
mod consecutive;
pub(super) use consecutive::rebind;
mod patch_clip;
pub(super) use patch_clip::clip_runs;

#[derive(Clone, Copy)]
pub(super) enum SceneDrawRoutes<'a> {
    Direct,
    Visible(&'a VisibilityScene, bool),
    Lod(&'a LodVisibility, bool),
}

impl<'a> SceneDrawRoutes<'a> {
    pub(super) fn indirect(self) -> bool {
        !matches!(self, Self::Direct)
    }
    pub(super) fn count(self, mesh: &SceneMesh) -> usize {
        match self {
            Self::Lod(lod, _) => lod.bin_count() as usize,
            _ => mesh.base_bins.len(),
        }
    }
    pub(super) fn base_batch(self, mesh: &SceneMesh, route: usize) -> usize {
        match self {
            Self::Lod(lod, _) => lod.base_batch(route) as usize,
            _ => mesh.base_bins[route].base_batch as usize,
        }
    }
    /// 所有光栅路径使用同版物理页地址；原CPU全局范围只供语义和透明排序。
    pub(super) fn geometry(self, mesh: &'a SceneMesh, route: usize) -> &'a GeometryDrawAddress {
        match self {
            Self::Lod(..) => &mesh.lod.bins[route].geometry,
            _ => &mesh.base_bins[route].geometry,
        }
    }
    /// 冷目录与实际Args索引模式一起安装；旧动态base模式没有多绘制消费者。
    pub(super) fn runs(self, mesh: &'a SceneMesh) -> Option<&'a RouteRuns> {
        use super::visibility::IndirectIndexMode::GlobalFirstInstance;
        match self {
            Self::Visible(v, _) if v.index_mode() == GlobalFirstInstance => {
                Some(&mesh.indirect_runs.visible)
            }
            Self::Lod(v, _) if v.index_mode() == GlobalFirstInstance => {
                Some(&mesh.indirect_runs.lod)
            }
            _ => None,
        }
    }

    /// 单条沿用普通间接调用；多条必须是同一view、拓扑与绑定状态的连续Args。
    pub(super) fn draw_run(
        self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        bins: std::ops::Range<u32>,
        edges: bool,
        cached_run: Option<(DrawCountRoute, usize)>,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) -> RenderWorkStats {
        if let Some((route, ordinal)) = cached_run {
            let counted = match self {
                // paid owner存在不等于本帧已生成Count；NoRender/无消费者后沿原Args。
                Self::Visible(v, true) => v.draw_count_run(pass, view, route, ordinal, uploads),
                Self::Lod(v, true) => v.draw_count_run(pass, view, route, ordinal, uploads),
                _ => None,
            };
            if let Some(work) = counted {
                return work;
            }
        }
        let count = bins.end - bins.start;
        if count == 0 {
            return RenderWorkStats::default();
        }
        if count == 1 {
            self.draw(pass, view, bins.start as usize, edges, uploads);
        } else {
            match self {
                Self::Visible(v, _) => v.draw_range(pass, view, bins, edges, uploads),
                Self::Lod(v, _) => v.draw_range(pass, view, bins, edges, uploads),
                Self::Direct => unreachable!("直接路径没有多绘制目录"),
            }
        }
        let mut work = RenderWorkStats::default();
        work.indirect_indexed(count);
        work
    }
    pub(super) fn draw(
        self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        route: usize,
        edges: bool,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) {
        if let Self::Visible(visible, _) = self {
            visible.retain_draw_resources(uploads);
        }
        match self {
            Self::Visible(visible, _) if edges => visible.draw_edges(pass, view, route),
            Self::Visible(visible, _) => visible.draw(pass, view, route),
            Self::Lod(lod, _) => lod.draw(pass, view, route, edges, uploads),
            Self::Direct => unreachable!("直接路由由原geometry/source范围提交"),
        }
    }
}

impl SceneRenderer {
    pub(super) fn draw_routes(
        &self,
        profile: RenderCanvasProfile,
        view: usize,
    ) -> SceneDrawRoutes<'_> {
        if profile == RenderCanvasProfile::Cad {
            return SceneDrawRoutes::Direct;
        }
        if self.lod_enabled {
            // 只消费本帧实际跑过的producer。显式distance可启用混色Scene表面；
            // edge_pass继续依据同色资格独立选择base有序边线，不能让工具顺序关闭表面筛选。
            return if self.lod_active_views[view] {
                SceneDrawRoutes::Lod(
                    self.lod.as_ref().expect("本帧获准LOD目录"),
                    self.draw_count_active_views[view],
                )
            } else {
                SceneDrawRoutes::Direct
            };
        }
        self.visibility
            .as_ref()
            .and_then(|v| v.scene.as_ref())
            .map_or(SceneDrawRoutes::Direct, |owner| {
                SceneDrawRoutes::Visible(owner, self.draw_count_active_views[view])
            })
    }
}
