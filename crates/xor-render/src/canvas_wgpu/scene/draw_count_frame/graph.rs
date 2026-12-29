//! 只取已获准actual descriptor与配对票据；同source身份复用不靠相同B猜测。
use super::super::draw_count::{DrawCountCatalog, DrawCountLayout, DrawCountSourceKind};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::production::{
    DrawCountGraphBuffer, DrawCountGraphLayout, DrawCountGraphSource, DrawCountGraphUsage as U,
};
use std::sync::Arc;

pub(super) fn matches_current(
    value: &DrawCountGraphLayout,
    kind: DrawCountSourceKind,
    source: &ResourceLease,
    count: &super::super::draw_count::GpuDrawCount,
    active: &[bool; super::super::MAX_VIEWPORTS],
) -> bool {
    let catalog = count.catalog();
    let layout = count.layout();
    let source_kind = match kind {
        DrawCountSourceKind::Visible => DrawCountGraphSource::Visibility,
        DrawCountSourceKind::Lod => DrawCountGraphSource::MeshLod,
    };
    value.source == Some(source_kind)
        && value
            .source_args
            .as_ref()
            .is_some_and(|b| b.allocation_id == source.id() && b.logical_bytes == source.bytes())
        && value.active_view_mask == active_mask(active)
        && value.entries == catalog.command_count
        && value.runs == catalog.run_count
        && value.source_bins == catalog.bin_count
        && value.source_depth_bytes == layout.source_depth_bytes
        && value.maximum_commands == catalog.max_count
        && value.params_stride == layout.params_stride
        && value.stage_stride == layout.scan_stage_stride
        && value.buffers.len() == 7
        && value
            .buffers
            .iter()
            .zip(count.leases())
            .all(|(b, lease)| b.allocation_id == lease.id() && b.logical_bytes == lease.bytes())
}

fn active_mask(active: &[bool; super::super::MAX_VIEWPORTS]) -> u32 {
    active
        .iter()
        .enumerate()
        .fold(0, |mask, (i, value)| mask | (u32::from(*value) << i))
}

pub(super) fn layout(
    source: DrawCountSourceKind,
    source_lease: &ResourceLease,
    catalog: &DrawCountCatalog,
    layout: &DrawCountLayout,
    sizes: [u64; 7],
    leases: &[ResourceLease; 7],
    active: &[bool; super::super::MAX_VIEWPORTS],
) -> Arc<DrawCountGraphLayout> {
    let usage = [
        U::Storage,
        U::Storage,
        U::Storage,
        U::StorageIndirect,
        U::StorageIndirect,
        U::Uniform,
        U::Uniform,
    ];
    Arc::new(DrawCountGraphLayout {
        source: Some(match source {
            DrawCountSourceKind::Visible => DrawCountGraphSource::Visibility,
            DrawCountSourceKind::Lod => DrawCountGraphSource::MeshLod,
        }),
        source_args: Some(DrawCountGraphBuffer {
            allocation_id: source_lease.id(),
            logical_bytes: source_lease.bytes(),
            usage: U::StorageIndirect,
        }),
        buffers: leases
            .iter()
            .zip(sizes)
            .zip(usage)
            .map(|((lease, bytes), usage)| {
                debug_assert_eq!(lease.bytes(), bytes);
                DrawCountGraphBuffer {
                    allocation_id: lease.id(),
                    logical_bytes: bytes,
                    usage,
                }
            })
            .collect(),
        active_view_mask: active_mask(active),
        entries: catalog.command_count,
        runs: catalog.run_count,
        source_bins: catalog.bin_count,
        source_depth_bytes: layout.source_depth_bytes,
        maximum_commands: catalog.max_count,
        params_stride: layout.params_stride,
        stage_stride: layout.scan_stage_stride,
    })
}
