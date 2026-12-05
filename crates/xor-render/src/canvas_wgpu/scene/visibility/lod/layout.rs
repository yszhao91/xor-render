//! 实际Buffer容量、绑定和动态偏移纯预检；全活版本计费由plan的独立账本准入。
use super::super::IndirectIndexMode;
use super::super::scan::{MAX_LEVELS, ScanLayout};
use super::validation::overflow;
use super::{abi::PARAM_BYTES, history::HISTORY_BYTES};
use crate::canvas_wgpu::{CanvasRenderError, scene::MAX_VIEWPORTS};

pub(super) struct LodLayout {
    pub(super) scan: ScanLayout,
    /// descriptor/error/catalog/selected/visible/args/bases/params/selectors/scratch/history。
    pub(super) sizes: [u64; 11],
    pub(super) stride: u64,
    pub(super) source_count: u32,
    pub(super) candidate_count: u32,
    pub(super) bin_count: u32,
    pub(super) error_count: u32,
    pub(super) capacity_bytes: u64,
    pub(super) index_mode: IndirectIndexMode,
}

impl LodLayout {
    #[cfg(test)]
    pub(super) fn new(
        limits: &wgpu::Limits,
        counts: [u64; 4],
        budget: u64,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_mode(limits, counts, budget, IndirectIndexMode::default())
    }

    /// 只改变实际bases描述；224B参数、候选压缩地址和其他十个Buffer保持不变。
    #[cfg(test)]
    pub(super) fn new_with_mode(
        limits: &wgpu::Limits,
        counts: [u64; 4],
        budget: u64,
        index_mode: IndirectIndexMode,
    ) -> Result<Self, CanvasRenderError> {
        Self::with_choices(limits, counts, 0, budget, index_mode)
    }

    pub(super) fn with_choices(
        limits: &wgpu::Limits,
        counts: [u64; 4],
        choices: u64,
        budget: u64,
        index_mode: IndirectIndexMode,
    ) -> Result<Self, CanvasRenderError> {
        let [sources, errors, bins, candidates] = counts;
        let catalog_rows = add(bins, choices)?;
        check("GPU LOD完整页目录", catalog_rows, u64::from(u32::MAX))?;
        let views = MAX_VIEWPORTS as u64;
        for count in counts {
            check("GPU LOD u32计数", count, u64::from(u32::MAX))?;
        }
        check(
            "GPU LOD source×view",
            mul(sources, views)?,
            u64::from(u32::MAX),
        )?;
        // 同时约束global first-instance可见段地址；16B bases不能取消该独立上界。
        check(
            "GPU LOD candidate×view",
            mul(candidates, views)?,
            u64::from(u32::MAX),
        )?;
        check(
            "GPU LOD args×view",
            mul(mul(bins, views)?, 2)?,
            u64::from(u32::MAX),
        )?;
        check(
            "GPU LOD Uniform绑定",
            PARAM_BYTES,
            limits.max_uniform_buffer_binding_size,
        )?;
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment).max(1);
        if !alignment.is_power_of_two() {
            return Err(super::validation::invalid());
        }
        let alignment = alignment.max(4);
        let stride = mul(PARAM_BYTES.div_ceil(alignment), alignment)?;
        let scan = ScanLayout::new(candidates as u32);
        let sizes = [
            mul(sources, 48)?.max(48),
            mul(errors, 16)?.max(16),
            mul(catalog_rows, 32)?.max(32),
            mul(mul(sources, views)?, 4)?.max(4),
            mul(mul(candidates, views)?, 4)?.max(4),
            mul(mul(bins, views)?, 40)?.max(40),
            if index_mode.global_first_instance() {
                16
            } else {
                mul(mul(bins.max(1), views)?, stride)?
            },
            mul(stride, views)?,
            mul(stride, MAX_LEVELS as u64)?,
            scan.bytes,
            mul(mul(sources, views)?, HISTORY_BYTES)?.max(HISTORY_BYTES),
        ];
        let storage_limit = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        for (index, bytes) in sizes.into_iter().enumerate() {
            let storage = !matches!(index, 6..=8);
            let limit = if storage {
                storage_limit
            } else {
                limits.max_buffer_size.min(u64::from(u32::MAX))
            };
            check("GPU LOD实际Buffer/whole binding", bytes, limit)?;
        }
        let groups = u64::from(limits.max_compute_workgroups_per_dimension);
        let max_items = mul(mul(groups, groups)?, 64)?;
        check(
            "GPU LOD二维分派",
            sources.max(candidates).max(bins),
            max_items,
        )?;
        let capacity_bytes = sizes.into_iter().try_fold(0_u64, add)?;
        check("GPU LOD单计划逻辑容量", capacity_bytes, budget)?;
        Ok(Self {
            scan,
            sizes,
            stride,
            source_count: sources as u32,
            candidate_count: candidates as u32,
            bin_count: bins as u32,
            error_count: errors as u32,
            capacity_bytes,
            index_mode,
        })
    }
}

pub(super) fn mul(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_mul(right).ok_or_else(overflow)
}

pub(super) fn add(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_add(right).ok_or_else(overflow)
}

fn check(
    resource: &'static str,
    required_bytes: u64,
    max_bytes: u64,
) -> Result<(), CanvasRenderError> {
    if required_bytes <= max_bytes {
        Ok(())
    } else {
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource,
            required_bytes,
            max_bytes,
        })
    }
}
