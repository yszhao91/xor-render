//! CPU原run到GPU压缩区的唯一映射；相同wire run可以引用同一个chunk区间。
use std::ops::Range;

/// 只决定实际源Args及原账本，不能由渲染请求另造预算域。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) enum DrawCountSourceKind {
    Visible,
    Lod,
}

/// 目录序号与原RouteRuns三个有序slice一一对应。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) enum DrawCountRoute {
    Surface,
    WireframeSurface,
    Edges,
}

impl DrawCountRoute {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Surface => 0,
            Self::WireframeSurface => 1,
            Self::Edges => 2,
        }
    }
}

/// 每个chunk仍消费原run的相同PSO/材质/几何页；尾部singleton保留raw间接绘制。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct DrawCountChunk {
    pub(in crate::canvas_wgpu::scene) bins: Range<u32>,
    pub(in crate::canvas_wgpu::scene) packed_run: Option<u32>,
}

/// 目录仅在冷场景计划中建立；当前GPU owner持Arc，稳定帧只借用slice。
pub(in crate::canvas_wgpu::scene) struct DrawCountCatalog {
    pub(in crate::canvas_wgpu::scene) bin_count: u32,
    pub(in crate::canvas_wgpu::scene) command_count: u32,
    pub(in crate::canvas_wgpu::scene) run_count: u32,
    pub(in crate::canvas_wgpu::scene) max_count: u32,
    /// 单view原Args slot（surface从0、edges从B开始）与packed run序号。
    pub(in crate::canvas_wgpu::scene) entries: Vec<[u32; 2]>,
    /// 扁平压缩区[first,end,0,0]；不含raw singleton，按原run内顺序复制五word。
    pub(in crate::canvas_wgpu::scene) runs: Vec<[u32; 4]>,
    pub(super) chunks: Vec<DrawCountChunk>,
    pub(super) routes: [Vec<Range<u32>>; 3],
    pub(super) packed_routes: [bool; 3],
}

impl DrawCountCatalog {
    /// 同冷版本每种真实route是否有Count消费者；稳定帧只读此值，不遍历run或chunk。
    pub(in crate::canvas_wgpu::scene) fn route_has_packed(&self, route: DrawCountRoute) -> bool {
        self.packed_routes[route.index()]
    }

    /// original_run来自实际RouteRuns的enumerate，不能用临时Range反查或按N重新建map。
    pub(in crate::canvas_wgpu::scene) fn chunks(
        &self,
        route: DrawCountRoute,
        original_run: usize,
    ) -> &[DrawCountChunk] {
        let range = &self.routes[route.index()][original_run];
        &self.chunks[range.start as usize..range.end as usize]
    }
}
