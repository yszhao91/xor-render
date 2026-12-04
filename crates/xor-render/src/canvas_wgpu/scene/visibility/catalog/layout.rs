//! 单版本可见目录的纯描述容量；无Device、GPU句柄或创建入口。
use super::super::super::MAX_VIEWPORTS;
use super::super::IndirectIndexMode;
use super::super::scan::{MAX_LEVELS, ScanLayout};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) struct VisibilityLayout {
    pub(super) scan: ScanLayout,
    pub(super) sizes: [u64; 4],
    pub(super) selector_bytes: u64,
    pub(super) params_bytes: u64,
    pub(super) stride: u64,
    pub(super) candidates: u32,
    pub(super) bins: u32,
    pub(super) index_mode: IndirectIndexMode,
}

impl VisibilityLayout {
    #[cfg(test)]
    pub(super) fn new(
        limits: &wgpu::Limits,
        candidates: u64,
        bins: u64,
        stride: u64,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_mode(
            limits,
            candidates,
            bins,
            stride,
            IndirectIndexMode::default(),
        )
    }

    /// 地址模式在目录创建时固定；global共享一个实际16B零Uniform而非逐bin槽。
    pub(super) fn new_with_mode(
        limits: &wgpu::Limits,
        candidates: u64,
        bins: u64,
        stride: u64,
        index_mode: IndirectIndexMode,
    ) -> Result<Self, CanvasRenderError> {
        check("GPU 可见性Uniform槽位", 176, stride)?;
        check(
            "GPU 可见性Uniform绑定",
            176,
            limits.max_uniform_buffer_binding_size,
        )?;
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment).max(1);
        if !stride.is_multiple_of(alignment) {
            return Err(CanvasRenderError::InvalidSceneInstance {
                object_id: "__xor_visibility_catalog".to_owned(),
                reason: "可见性Uniform动态偏移未对齐",
            });
        }
        let views = MAX_VIEWPORTS as u64;
        let slots = multiply(candidates, views)?;
        // Global把此地址写入Args第五项；不能依靠legacy bases容量间接限制u32范围。
        check("GPU 可见索引 u32 空间", slots, u64::from(u32::MAX))?;
        check("GPU 批次目录 u32 空间", bins, u64::from(u32::MAX))?;
        check(
            "GPU 间接参数 u32 空间",
            multiply(multiply(bins, views)?, 2)?,
            u64::from(u32::MAX),
        )?;
        let scan = ScanLayout::new(candidates as u32);
        let sizes = [
            multiply(slots, 4)?.max(4),
            multiply(multiply(bins, views)?, 40)?.max(40),
            multiply(bins, 32)?.max(32),
            if index_mode.global_first_instance() {
                16
            } else {
                multiply(multiply(bins.max(1), views)?, stride)?.max(16)
            },
        ];
        let selector_bytes = multiply(stride, MAX_LEVELS as u64)?;
        let params_bytes = multiply(stride, views)?;
        let storage_limit = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        check("GPU 前缀扫描容量", scan.bytes, storage_limit)?;
        let max_items = u64::from(limits.max_compute_workgroups_per_dimension)
            .pow(2)
            .saturating_mul(64);
        check("GPU 可见性二维分派容量", candidates.max(bins), max_items)?;
        for (name, size, storage) in [
            ("GPU 可见索引", sizes[0], true),
            ("GPU 间接参数", sizes[1], true),
            ("GPU 批次目录", sizes[2], true),
            ("GPU 批次偏移", sizes[3], false),
            ("GPU 扫描层偏移", selector_bytes, false),
            ("GPU 可见性视图参数", params_bytes, false),
        ] {
            let limit = if storage {
                storage_limit
            } else {
                limits.max_buffer_size.min(u64::from(u32::MAX))
            };
            check(name, size, limit)?;
        }
        Ok(Self {
            scan,
            sizes,
            selector_bytes,
            params_bytes,
            stride,
            candidates: candidates as u32,
            bins: bins as u32,
            index_mode,
        })
    }

    /// 既有固定params计一次；扫描和空间stats共用scratch，不能再重复加scratch总量。
    pub(super) fn capacity_bytes(
        &self,
        limits: &wgpu::Limits,
        tree_bytes: u64,
        stats_bytes: u64,
        budget: u64,
    ) -> Result<u64, CanvasRenderError> {
        let max_bytes = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        check("空间节点/排列", tree_bytes, max_bytes)?;
        check(
            "空间 flags/扫描/计数",
            add(self.scan.bytes, stats_bytes)?,
            max_bytes,
        )?;
        let total = self
            .sizes
            .into_iter()
            .chain([
                self.params_bytes,
                self.scan.bytes,
                self.selector_bytes,
                tree_bytes,
                stats_bytes,
            ])
            .try_fold(0, add)?;
        check("GPU 可见性容量预算", total, budget)?;
        Ok(total)
    }
}

fn multiply(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_mul(right).ok_or_else(overflow)
}

fn add(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_add(right).ok_or_else(overflow)
}

fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "GPU 可见性容量算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}

fn check(
    resource: &'static str,
    required_bytes: u64,
    max_bytes: u64,
) -> Result<(), CanvasRenderError> {
    if required_bytes > max_bytes {
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource,
            required_bytes,
            max_bytes,
        })
    } else {
        Ok(())
    }
}
