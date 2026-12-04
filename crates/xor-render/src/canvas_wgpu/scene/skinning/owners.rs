//! 实际Buffer和原账本lease由唯一工厂配对；编码读者与submitted快照共持同owner。
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::{Arc, atomic::AtomicBool};
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct OwnedBuffer {
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
}
impl OwnedBuffer {
    pub(super) fn new(
        device: &wgpu::Device,
        label: &str,
        lease: ResourceLease,
        usage: wgpu::BufferUsages,
        data: Option<&[u8]>,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: lease.bytes(),
            usage,
            mapped_at_creation: data.is_some(),
        });
        if let Some(data) = data {
            assert!(data.len() as u64 <= lease.bytes());
            if !data.is_empty() {
                buffer
                    .get_mapped_range_mut(..data.len() as u64)
                    .copy_from_slice(data);
            }
            buffer.unmap();
        }
        Self { buffer, lease }
    }
}
pub(in crate::canvas_wgpu::scene) struct SkinPage {
    pub vertices: OwnedBuffer,
    pub positions: OwnedBuffer,
    pub vertex_count: u32,
}
pub(super) struct SkinJob {
    pub page: usize,
    pub influences: OwnedBuffer,
    pub palette: OwnedBuffer,
    pub params: OwnedBuffer,
    pub groups: [u32; 2],
    pub morph: Option<OwnedBuffer>,
}
pub(in crate::canvas_wgpu::scene) struct SkinResources {
    pub sources: Arc<super::catalog::SkinningSources>,
    pub pages: Vec<Option<Arc<SkinPage>>>,
    pub influences: Vec<Vec<(usize, OwnedBuffer)>>,
    pub morphs: Vec<(usize, OwnedBuffer)>,
    pub ready: AtomicBool,
    pub encoded: AtomicBool,
}
pub(super) struct PendingSkinWork {
    pub resources: Arc<SkinResources>,
    pub jobs: Vec<SkinJob>,
    /// 仅真正已提交结果可作种子；None读本帧完整rest页，不能读取被取消的A。
    pub seeds: Vec<(usize, Option<Arc<SkinPage>>)>,
    pub initializers: Vec<(usize, OwnedBuffer, [u32; 2])>,
}
