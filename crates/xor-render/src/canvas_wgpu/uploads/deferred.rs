//! 提交前Prelude专用预付暂存；不进入上传重放日志，也不借取消帧发布history。
use super::{FrameUploadPool, FrameUploads};
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

struct DeferredCharge {
    bytes: u64,
    account: Arc<AtomicU64>,
}
impl DeferredCharge {
    fn reserve(
        account: &Arc<AtomicU64>,
        bytes: u64,
        limit: u64,
    ) -> Result<Self, CanvasRenderError> {
        let mut current = account.load(Ordering::Acquire);
        loop {
            let required =
                current
                    .checked_add(bytes)
                    .ok_or(CanvasRenderError::UploadBudgetExceeded {
                        requested_bytes: bytes,
                        reserved_bytes: current,
                        max_bytes: limit,
                    })?;
            if required > limit {
                return Err(CanvasRenderError::UploadBudgetExceeded {
                    requested_bytes: bytes,
                    reserved_bytes: current,
                    max_bytes: limit,
                });
            }
            match account.compare_exchange_weak(
                current,
                required,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Ok(Self {
                        bytes,
                        account: account.clone(),
                    });
                }
                Err(actual) => current = actual,
            }
        }
    }
}
impl Drop for DeferredCharge {
    fn drop(&mut self) {
        self.account.fetch_sub(self.bytes, Ordering::AcqRel);
    }
}
/// 联合纯计划时先收费；失败Drop退款，commit才创建真实mapped Buffer。
pub(in crate::canvas_wgpu) struct DeferredStagingPlan {
    charge: DeferredCharge,
}
/// 原计划预付的独占mapped owner；prepare只有一次CPU写+unmap+Copy，不创建或等待。
pub(in crate::canvas_wgpu) struct DeferredStaging {
    buffer: wgpu::Buffer,
    charge: DeferredCharge,
    written: bool,
    initialized: bool,
}
impl FrameUploads<'_> {
    pub(in crate::canvas_wgpu) fn plan_deferred(
        &self,
        bytes: u64,
    ) -> Result<DeferredStagingPlan, CanvasRenderError> {
        self.pool.plan_deferred(bytes)
    }
}
impl FrameUploadPool {
    /// 仅观察原暂存收费Atomic；不保留GPU资源、凭证或创建另一份预算权威。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn test_reserved_owner(&self) -> Arc<AtomicU64> {
        self.reserved.clone()
    }
    pub(in crate::canvas_wgpu) fn plan_deferred(
        &self,
        bytes: u64,
    ) -> Result<DeferredStagingPlan, CanvasRenderError> {
        // 独立小slab保守不复用idle块；原pool.limit绝不提高。
        if bytes == 0
            || !bytes.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
            || bytes > self.max_chunk
            || bytes > self.device.limits().max_buffer_size
        {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "提交Prelude预付mapped暂存",
                required_bytes: bytes,
                max_bytes: self.max_chunk,
            });
        }
        Ok(DeferredStagingPlan {
            charge: DeferredCharge::reserve(&self.reserved, bytes, self.limit)?,
        })
    }
}
impl DeferredStagingPlan {
    pub(in crate::canvas_wgpu) fn capacity(&self) -> u64 {
        self.charge.bytes
    }
    pub(in crate::canvas_wgpu) fn commit(self, device: &wgpu::Device) -> DeferredStaging {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor prepaid temporal deferred view staging"),
            size: self.charge.bytes,
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        DeferredStaging {
            buffer,
            charge: self.charge,
            written: false,
            initialized: false,
        }
    }
}
impl DeferredStaging {
    /// 原完整初始化入口；仍只有一份mapped写入与Copy实现。
    pub(in crate::canvas_wgpu) fn write_and_copy(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
        bytes: &[u8],
    ) {
        assert_eq!(bytes.len() as u64, self.charge.bytes);
        self.initialize_prefix(bytes);
        self.copy_to(encoder, target);
    }
    /// 已准入初始化前缀；尾部归本次独立版本填零，不在提交期创建或准入资源。
    pub(in crate::canvas_wgpu) fn initialize_prefix(&mut self, bytes: &[u8]) {
        assert!(bytes.len() as u64 <= self.charge.bytes);
        self.initialize_with(|mapped| {
            if bytes.len() != mapped.len() {
                mapped.slice(bytes.len()..).fill(0);
            }
            if !bytes.is_empty() {
                mapped.slice(..bytes.len()).copy_from_slice(bytes);
            }
        });
    }
    /// 通用pitch拷贝：只写已预付mapped slab，padding清零；空作者数据表示全零。
    pub(in crate::canvas_wgpu) fn initialize_rows(
        &mut self,
        bytes: &[u8],
        row: u32,
        pitch: u32,
        rows: u64,
    ) {
        assert!(row <= pitch);
        assert_eq!(u64::from(pitch) * rows, self.charge.bytes);
        assert!(bytes.is_empty() || bytes.len() as u64 == u64::from(row) * rows);
        self.initialize_with(|mapped| {
            mapped.slice(..).fill(0);
            if !bytes.is_empty() {
                for y in 0..rows as usize {
                    let src = y * row as usize;
                    let dst = y * pitch as usize;
                    mapped
                        .slice(dst..dst + row as usize)
                        .copy_from_slice(&bytes[src..src + row as usize]);
                }
            }
        });
    }
    fn initialize_with(&mut self, write: impl FnOnce(&mut wgpu::BufferViewMut)) {
        assert!(!self.initialized && !self.written, "独立暂存只初始化一次");
        {
            let mut mapped = self.buffer.get_mapped_range_mut(..);
            write(&mut mapped);
        }
        self.buffer.unmap();
        self.initialized = true;
    }
    /// 相同预付slab的纹理上传，布局由生产Owner先验证，不提交或分配。
    pub(in crate::canvas_wgpu) fn copy_to_texture(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        mip: u32,
        extent: wgpu::Extent3d,
        pitch: u32,
    ) {
        assert!(self.initialized && !self.written);
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(extent.height),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            extent,
        );
        self.written = true;
    }
    /// 唯一实际mapped源；资源图在同Owner存活期间借此容量，不能假造上传资源。
    pub(in crate::canvas_wgpu) fn capacity(&self) -> u64 {
        self.charge.bytes
    }
    pub(in crate::canvas_wgpu) fn copy_to(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
    ) {
        assert!(
            self.initialized && !self.written,
            "暂存必须初始化且只能Copy一次"
        );
        assert_eq!(target.size(), self.charge.bytes);
        encoder.copy_buffer_to_buffer(&self.buffer, 0, target, 0, self.charge.bytes);
        self.written = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prepaid_deferred_exact_budget_rejects_atomically_and_cancellation_refunds() {
        let account = Arc::new(AtomicU64::new(65536));
        assert!(DeferredCharge::reserve(&account, 4096, 69631).is_err());
        assert_eq!(account.load(Ordering::Acquire), 65536);
        let charge = Arc::new(DeferredCharge::reserve(&account, 4096, 69632).unwrap());
        assert_eq!(account.load(Ordering::Acquire), 69632);
        assert!(DeferredCharge::reserve(&account, 4, 69632).is_err());
        let held = charge.clone();
        drop(charge);
        assert_eq!(account.load(Ordering::Acquire), 69632);
        drop(held);
        assert_eq!(account.load(Ordering::Acquire), 65536);
        let cancelled = DeferredStagingPlan {
            charge: DeferredCharge::reserve(&account, 4096, 69632).unwrap(),
        };
        drop(cancelled);
        assert_eq!(account.load(Ordering::Acquire), 65536);
        account.store(u64::MAX, Ordering::Release);
        assert!(DeferredCharge::reserve(&account, 4, u64::MAX).is_err());
        assert_eq!(account.load(Ordering::Acquire), u64::MAX);
    }
}
