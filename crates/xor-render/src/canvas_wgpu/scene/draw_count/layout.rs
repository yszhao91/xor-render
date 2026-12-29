//! 七个真实descriptor的checked容量；不把原Args或其他producer scratch计作退款。
mod abi;
mod checks;

pub(in crate::canvas_wgpu::scene) use abi::{DrawCountParams, DrawCountScanStage};

use super::catalog::CatalogShape;
#[cfg(test)]
use super::DrawCountCatalog;
use crate::canvas_wgpu::{
    scene::{visibility::scan::ScanLayout, MAX_VIEWPORTS},
    CanvasRenderError,
};
use checks::{add, check, mul, overflow};

pub(in crate::canvas_wgpu::scene) struct DrawCountLayout {
    /// Entry/Run/Scratch/Packed/Count/Params/ScanStages，与获准lease顺序一致。
    pub(in crate::canvas_wgpu::scene) sizes: [u64; 7],
    pub(in crate::canvas_wgpu::scene) capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene) scan: ScanLayout,
    pub(in crate::canvas_wgpu::scene) params_stride: u64,
    pub(in crate::canvas_wgpu::scene) scan_stage_stride: u64,
    pub(in crate::canvas_wgpu::scene) stage_count: u32,
    /// 实际source factory必须来自同B producer；这项只验证，不重复收费。
    pub(in crate::canvas_wgpu::scene) source_args_bytes: u64,
    /// 同一分配中的可选深度命令，单位 B。只在普通可见性域存在。
    pub(in crate::canvas_wgpu::scene) source_depth_bytes: u64,
}

impl DrawCountLayout {
    /// 当前cold Arc重新COW时只读缓存数量；不逐帧扫描Entry或重算材质run。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn new(
        limits: &wgpu::Limits,
        catalog: &DrawCountCatalog,
    ) -> Result<Self, CanvasRenderError> {
        if catalog.entries.len() != catalog.command_count as usize
            || catalog.runs.len() != catalog.run_count as usize
            || catalog.max_count < 2
        {
            return Err(checks::invalid("压缩目录缓存数量与实际冷目录不一致"));
        }
        Self::from_shape(
            limits,
            CatalogShape {
                bins: catalog.bin_count,
                max_count: catalog.max_count,
                commands: catalog.command_count,
                runs: catalog.run_count,
                chunks: 0,
            },
        )
    }

    pub(super) fn from_shape(
        limits: &wgpu::Limits,
        shape: CatalogShape,
    ) -> Result<Self, CanvasRenderError> {
        if shape.commands == 0 || shape.runs == 0 {
            return Err(checks::invalid("空压缩目录不应创建GPU布局或种子"));
        }
        checks::pipeline(limits)?;
        let views = MAX_VIEWPORTS as u64;
        let commands = u64::from(shape.commands);
        let runs = u64::from(shape.runs);
        let source_slots = mul(mul(u64::from(shape.bins), 2)?, views)?;
        for slots in [source_slots, mul(commands, views)?, mul(runs, views)?] {
            check("GPU DrawCount u32索引空间", slots, u64::from(u32::MAX))?;
        }
        // 原ScanLayout的offset是u32；先checked求和，不能向它传任意u32 M。
        let mut items = commands;
        let mut scan_items = 0;
        let mut levels = 0;
        loop {
            scan_items = add(scan_items, items)?;
            levels += 1;
            if items <= 64 {
                break;
            }
            items = items.div_ceil(64);
        }
        check("GPU DrawCount扫描层数", levels, 6)?;
        check("GPU DrawCount扫描u32地址", scan_items, u64::from(u32::MAX))?;
        let scan = ScanLayout::new(shape.commands);
        debug_assert_eq!(scan.bytes, mul(scan_items, 4)?);
        let stage_count = u32::try_from(scan.count.max(1)).map_err(|_| overflow())?;
        let params_stride = checks::stride(limits, 112)?;
        let scan_stage_stride = checks::stride(limits, 16)?;
        let sizes = [
            mul(commands, 8)?,
            mul(runs, 16)?,
            scan.bytes,
            mul(mul(commands, views)?, 20)?,
            mul(mul(runs, views)?, 4)?,
            mul(params_stride, views)?,
            mul(scan_stage_stride, u64::from(stage_count))?,
        ];
        let storage_limit = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        let source_args_bytes = mul(source_slots, 20)?;
        check(
            "GPU DrawCount来源Args whole binding",
            source_args_bytes,
            storage_limit,
        )?;
        for (index, bytes) in sizes.into_iter().enumerate() {
            let limit = if index < 5 {
                storage_limit
            } else {
                limits.max_buffer_size
            };
            check("GPU DrawCount实际Buffer/whole binding", bytes, limit)?;
        }
        check(
            "GPU DrawCount参数动态偏移",
            mul(params_stride, views - 1)?,
            u64::from(u32::MAX),
        )?;
        check(
            "GPU DrawCount扫描动态偏移",
            mul(scan_stage_stride, u64::from(stage_count - 1))?,
            u64::from(u32::MAX),
        )?;
        let groups = u64::from(limits.max_compute_workgroups_per_dimension);
        check(
            "GPU DrawCount二维分派容量",
            commands,
            mul(mul(groups, groups)?, 64)?,
        )?;
        let capacity_bytes = sizes.into_iter().try_fold(0, add)?;
        Ok(Self {
            sizes,
            capacity_bytes,
            scan,
            params_stride,
            scan_stage_stride,
            stage_count,
            source_args_bytes,
            source_depth_bytes: 0,
        })
    }
}
