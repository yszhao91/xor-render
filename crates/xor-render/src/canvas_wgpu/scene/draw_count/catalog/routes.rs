//! 有序冷目录采用线性merge，只有完整run相等才共享surface存储，子段独立展开。
use crate::canvas_wgpu::scene::mesh::{IndirectRun, RouteRuns};

/// 仅首次Count/新source的冷纯计划调用；Reuse必须读取catalog.route_has_packed。
/// 实际max已获准且至少2时，长度至少2的原run必有packed chunk；这里不替代目录严验。
pub(in crate::canvas_wgpu::scene) fn inspect_actual_routes(routes: &RouteRuns) -> [bool; 3] {
    [&routes.surface, &routes.wireframe_surface, &routes.edges].map(|route| {
        route.iter().any(|run| {
            run.bins
                .end
                .checked_sub(run.bins.start)
                .is_some_and(|len| len >= 2)
        })
    })
}

pub(super) fn matching_surface(
    surface: &[IndirectRun],
    wire: &IndirectRun,
    cursor: &mut usize,
) -> Option<usize> {
    while *cursor < surface.len() && surface[*cursor].bins.start < wire.bins.start {
        *cursor += 1;
    }
    surface
        .get(*cursor)
        .filter(|candidate| *candidate == wire)
        .map(|_| *cursor)
}
