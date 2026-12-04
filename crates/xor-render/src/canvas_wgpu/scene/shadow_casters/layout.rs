//! 全部实际descriptor的纯checked容量；动态地址和global first_instance独立核对。
use super::super::visibility::{
    IndirectIndexMode,
    scan::{MAX_LEVELS, ScanLayout},
};
use super::{BASES, PARAMS, STAGES};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) struct CasterLayout {
    pub(super) scan: ScanLayout,
    pub(super) sizes: [u64; 7],
    pub(super) stride: u64,
    pub(super) candidates: u32,
    pub(super) bins: u32,
    pub(super) families: u32,
    pub(super) cascades: u32,
    pub(super) routes: u32,
    pub(super) mode: IndirectIndexMode,
}

impl CasterLayout {
    pub(super) fn new(
        limits: &wgpu::Limits,
        candidates: u64,
        bins: u64,
        families: u32,
        cascades: u32,
        mode: IndirectIndexMode,
    ) -> Result<Self, CanvasRenderError> {
        Self::build(limits, candidates, bins, families, cascades, mode, 16)
    }
    /// 局部面平铺入口；不是放宽方向CSM的十六族合同。
    pub(super) fn new_flat(
        limits: &wgpu::Limits,
        candidates: u64,
        bins: u64,
        faces: u32,
        mode: IndirectIndexMode,
    ) -> Result<Self, CanvasRenderError> {
        Self::build(limits, candidates, bins, faces, 1, mode, 48)
    }
    #[allow(clippy::too_many_arguments)]
    fn build(
        limits: &wgpu::Limits,
        candidates: u64,
        bins: u64,
        families: u32,
        cascades: u32,
        mode: IndirectIndexMode,
        max_families: u32,
    ) -> Result<Self, CanvasRenderError> {
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        if alignment == 0
            || !alignment.is_power_of_two()
            || !(1..=max_families).contains(&families)
            || !matches!(cascades, 1 | 2 | 4)
        {
            return Err(invalid());
        }
        let routes = families.checked_mul(cascades).ok_or_else(overflow)?;
        check("caster级联route上限", u64::from(routes), 64)?;
        let stride = mul(176_u64.div_ceil(alignment), alignment)?;
        check(
            "caster参数绑定",
            176,
            limits.max_uniform_buffer_binding_size,
        )?;
        check("caster候选u32", candidates, u64::from(u32::MAX))?;
        check("caster目录u32", bins, u64::from(u32::MAX))?;
        let slots = mul(candidates, u64::from(routes))?;
        check("caster引用u32地址", slots, u64::from(u32::MAX))?;
        check(
            "caster双route Args地址",
            mul(mul(bins, u64::from(routes))?, 2)?,
            u64::from(u32::MAX),
        )?;
        // scan各层offset也是u32；F=1时不能借旧camera的16倍限制间接保证安全。
        let mut scan_words = 0_u64;
        let mut items = candidates;
        while items > 0 {
            scan_words = scan_words.checked_add(items).ok_or_else(overflow)?;
            check("caster扫描u32地址", scan_words, u64::from(u32::MAX))?;
            if items <= 64 {
                break;
            }
            items = items.div_ceil(64);
        }
        let scan = ScanLayout::new(candidates as u32);
        let sizes = [
            mul(stride, u64::from(routes))?,
            mul(bins, 32)?.max(32),
            mul(stride, MAX_LEVELS as u64)?,
            scan.bytes,
            mul(slots, 4)?.max(4),
            mul(mul(bins, u64::from(routes))?, 40)?.max(40),
            if mode.global_first_instance() {
                16
            } else {
                mul(mul(bins.max(1), u64::from(routes))?, stride)?
            },
        ];
        let storage_limit = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        for (index, size) in sizes.iter().copied().enumerate() {
            let uniform = matches!(index, PARAMS | STAGES | BASES);
            check(
                "caster实际Buffer容量",
                size,
                if uniform {
                    limits.max_buffer_size.min(u64::from(u32::MAX))
                } else {
                    storage_limit
                },
            )?;
        }
        let items = u64::from(limits.max_compute_workgroups_per_dimension)
            .saturating_pow(2)
            .saturating_mul(64);
        check("caster二维dispatch", candidates.max(bins), items)?;
        Ok(Self {
            scan,
            sizes,
            stride,
            candidates: candidates as u32,
            bins: bins as u32,
            families,
            cascades,
            routes,
            mode,
        })
    }
}

pub(super) fn mul(a: u64, b: u64) -> Result<u64, CanvasRenderError> {
    a.checked_mul(b).ok_or_else(overflow)
}
pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "独立caster容量算术",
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
pub(super) fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_shadow_casters".into(),
        reason: "独立caster目录/family/动态偏移无效",
    }
}
