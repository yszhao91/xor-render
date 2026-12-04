//! 一次mapped初始化的不可变Cook参数slab，64B行与动态偏移预检。
use super::{layout::capacity_overflow, recipes::Recipe};
use crate::canvas_wgpu::CanvasRenderError;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CookParameters {
    pub extent_face_mip: [u32; 4],
    pub counts_origin: [u32; 4],
    pub source_layout: [u32; 4],
    pub roughness_misc: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SlabLayout {
    pub stride: u64,
    pub bytes: u64,
}

impl SlabLayout {
    pub(super) fn new(limits: &wgpu::Limits, count: usize) -> Result<Self, CanvasRenderError> {
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        if alignment == 0 || limits.max_uniform_buffer_binding_size < 64 {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "Cook参数Uniform对齐或64B绑定不受支持",
            });
        }
        let stride = 64_u64
            .checked_add(alignment - 1)
            .and_then(|n| n.checked_div(alignment))
            .and_then(|n| n.checked_mul(alignment))
            .ok_or_else(capacity_overflow)?;
        let count = u64::try_from(count).map_err(|_| capacity_overflow())?;
        let bytes = count.checked_mul(stride).ok_or_else(capacity_overflow)?;
        let last = count.checked_sub(1).and_then(|n| n.checked_mul(stride));
        if bytes == 0
            || !bytes.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
            || bytes > limits.max_buffer_size
            || last.is_none_or(|offset| offset > u64::from(u32::MAX))
            || last
                .and_then(|offset| offset.checked_add(64))
                .is_none_or(|span| span > bytes)
            || usize::try_from(bytes).is_err()
        {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "Cook参数slab实际容量或动态偏移超出设备/地址范围",
            });
        }
        Ok(Self { stride, bytes })
    }

    pub(super) fn offset(self, index: usize) -> u32 {
        u32::try_from(index as u64 * self.stride).expect("完整参数slab已在纯计划验证")
    }

    pub(super) fn initialize(self, buffer: &wgpu::Buffer, recipes: &[Recipe]) {
        let mut mapped = buffer.slice(..).get_mapped_range_mut();
        for (index, recipe) in recipes.iter().enumerate() {
            let offset = self.offset(index) as usize;
            mapped
                .slice(offset..offset + 64)
                .copy_from_slice(bytemuck::bytes_of(&recipe.params));
        }
        drop(mapped);
        buffer.unmap();
    }
}
