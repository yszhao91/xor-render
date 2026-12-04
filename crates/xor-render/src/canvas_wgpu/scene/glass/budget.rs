//! descriptor实际容量和dynamic offset纯预检；沿原target/scene-table限额。
use crate::canvas_wgpu::CanvasRenderError;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GlassExtent {
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
    pub color_bytes: u64,
    pub depth_bytes: u64,
}
impl GlassExtent {
    pub(super) fn new(l: &wgpu::Limits, extent: [u32; 2]) -> Result<Self, CanvasRenderError> {
        let [width, height] = extent;
        if width == 0
            || height == 0
            || width > l.max_texture_dimension_2d
            || height > l.max_texture_dimension_2d
        {
            return Err(invalid("玻璃背景尺寸超出获准Device"));
        }
        let mut w = width;
        let mut h = height;
        let mut color_bytes = 0u64;
        let mut mip_count = 0;
        loop {
            color_bytes = color_bytes
                .checked_add(u64::from(w) * u64::from(h) * 8)
                .ok_or_else(|| invalid("玻璃pyramid容量溢出"))?;
            mip_count += 1;
            if w == 1 && h == 1 {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        Ok(Self {
            width,
            height,
            mip_count,
            color_bytes,
            depth_bytes: u64::from(width) * u64::from(height) * 4,
        })
    }
}
pub(super) fn slab(
    l: &wgpu::Limits,
    row: u64,
    count: usize,
) -> Result<(u64, u64), CanvasRenderError> {
    if l.max_uniform_buffer_binding_size < row {
        return Err(invalid("玻璃Uniform行超出获准binding limit"));
    }
    let alignment = u64::from(l.min_uniform_buffer_offset_alignment).max(1);
    let stride = row.div_ceil(alignment) * alignment;
    let bytes = stride
        .checked_mul(count as u64)
        .ok_or_else(|| invalid("玻璃slab容量溢出"))?;
    if bytes > l.max_buffer_size || bytes > u64::from(u32::MAX) {
        return Err(invalid("玻璃slab或dynamic offset超出实际Device"));
    }
    Ok((stride, bytes))
}
pub(in crate::canvas_wgpu::scene) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_glass".into(),
        reason,
    }
}
pub(super) fn reserve(
    budget: &crate::canvas_wgpu::resource_budget::ResourceBudget,
    bytes: u64,
) -> Result<crate::canvas_wgpu::resource_budget::ResourceReservation, CanvasRenderError> {
    budget
        .reserve(bytes)
        .map_err(|e| super::super::materials::budget_error(e, bytes))
}
