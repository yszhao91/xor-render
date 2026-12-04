//! 实际原HDR tickets到descriptor的唯一转换；没有新资源管理器或预算。
use super::super::{
    cache::CookScratch,
    layout::{
        DFG_SIZE, DIFFUSE_SIZE, EnvironmentLayout, PREFILTER_MIPS, PREFILTER_SIZE, PROJECTION_SIZE,
    },
    tickets::HdrTickets,
};
use crate::{
    canvas_wgpu::resource_budget::ResourceLease,
    production::{ReflectionProbeGraphFormat as F, ReflectionProbeGraphResource as R},
};
pub(super) fn resource(
    lease: &ResourceLease,
    extent: [u32; 2],
    layers: u32,
    mips: u32,
    format: F,
) -> R {
    R {
        allocation_id: lease.id(),
        logical_bytes: lease.bytes(),
        extent,
        layers,
        mip_count: mips,
        format,
    }
}
pub(super) fn uniform(lease: &ResourceLease) -> R {
    resource(lease, [1, 1], 1, 1, F::Uniform)
}
pub(super) fn tickets(t: &HdrTickets, l: &EnvironmentLayout, dfg: &ResourceLease) -> [R; 8] {
    [
        resource(&t.panorama, l.source_extent, 1, 1, F::Rgba16Float),
        resource(
            &t.source_cube,
            [l.source_cube_size; 2],
            6,
            l.source_mip_count,
            F::Rgba16Float,
        ),
        resource(
            &t.projection_radiance,
            [PROJECTION_SIZE; 2],
            6,
            1,
            F::Rgba32Float,
        ),
        resource(
            &t.projection_directions,
            [PROJECTION_SIZE; 2],
            6,
            1,
            F::Rgba32Float,
        ),
        resource(&t.diffuse, [DIFFUSE_SIZE; 2], 6, 1, F::Rgba16Float),
        resource(
            &t.prefilter,
            [PREFILTER_SIZE; 2],
            6,
            PREFILTER_MIPS,
            F::Rgba16Float,
        ),
        resource(dfg, [DFG_SIZE; 2], 1, 1, F::Rgba16Float),
        uniform(&t.slab),
    ]
}
pub(super) fn scratch(
    s: &CookScratch,
    v: &super::super::cache::HdrVersion,
) -> ([R; 8], Vec<ResourceLease>) {
    let leases = vec![
        s.panorama.lease.clone(),
        v.source_cube.lease.clone(),
        s.projection_radiance.lease.clone(),
        s.projection_directions.lease.clone(),
        v.diffuse.lease.clone(),
        v.prefilter.lease.clone(),
        v.dfg.binding.lease.clone(),
        s.slab.lease.clone(),
    ];
    let l = &v.layout;
    let resources = [
        resource(&leases[0], l.source_extent, 1, 1, F::Rgba16Float),
        resource(
            &leases[1],
            [l.source_cube_size; 2],
            6,
            l.source_mip_count,
            F::Rgba16Float,
        ),
        resource(&leases[2], [PROJECTION_SIZE; 2], 6, 1, F::Rgba32Float),
        resource(&leases[3], [PROJECTION_SIZE; 2], 6, 1, F::Rgba32Float),
        resource(&leases[4], [DIFFUSE_SIZE; 2], 6, 1, F::Rgba16Float),
        resource(
            &leases[5],
            [PREFILTER_SIZE; 2],
            6,
            PREFILTER_MIPS,
            F::Rgba16Float,
        ),
        resource(&leases[6], [DFG_SIZE; 2], 1, 1, F::Rgba16Float),
        uniform(&leases[7]),
    ];
    (resources, leases)
}
