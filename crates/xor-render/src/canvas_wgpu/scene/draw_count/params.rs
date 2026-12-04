//! immutable目录的16个view参数行；不引入每帧Copy或第二份camera/mask。
use super::{DrawCountCatalog, DrawCountLayout, DrawCountParams, DrawCountScanStage};
use crate::canvas_wgpu::scene::MAX_VIEWPORTS;

pub(super) fn parameters(catalog: &DrawCountCatalog, layout: &DrawCountLayout) -> Vec<u8> {
    let mut bytes = vec![0; layout.sizes[5] as usize];
    for view in 0..MAX_VIEWPORTS {
        let value = DrawCountParams {
            counts: [
                catalog.command_count,
                catalog.run_count,
                catalog.bin_count * 2,
                view as u32,
            ],
            levels: layout.scan.levels,
        };
        let offset = view * layout.params_stride as usize;
        bytes[offset..offset + 112].copy_from_slice(bytemuck::bytes_of(&value));
    }
    bytes
}

pub(super) fn stages(layout: &DrawCountLayout) -> Vec<u8> {
    let mut bytes = vec![0; layout.sizes[6] as usize];
    for level in 0..layout.stage_count {
        let value = DrawCountScanStage {
            counts: [level, 0, 0, 0],
        };
        let offset = level as usize * layout.scan_stage_stride as usize;
        bytes[offset..offset + 16].copy_from_slice(bytemuck::bytes_of(&value));
    }
    bytes
}
