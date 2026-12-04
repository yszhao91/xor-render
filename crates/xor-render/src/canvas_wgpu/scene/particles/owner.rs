//! 每个真实Buffer与同原账本凭证成对；绑定/旧命令不能使费用提前退款。
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::DeferredStaging};
use std::sync::Arc;
#[derive(Debug)]
pub(super) struct OwnedBuffer {
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
}
impl OwnedBuffer {
    pub(super) fn new(
        device: &wgpu::Device,
        lease: ResourceLease,
        usage: wgpu::BufferUsages,
        bytes: Option<&[u8]>,
    ) -> Arc<Self> {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor original-budget particle buffer"),
            size: lease.bytes(),
            usage,
            mapped_at_creation: bytes.is_some(),
        });
        if let Some(bytes) = bytes {
            buffer.get_mapped_range_mut(..).copy_from_slice(bytes);
            buffer.unmap();
        }
        Arc::new(Self { buffer, lease })
    }
}
#[derive(Clone)]
pub(super) struct ParticleBuffers {
    pub input: Arc<OwnedBuffer>,
    pub output: Arc<OwnedBuffer>,
    pub live: Arc<OwnedBuffer>,
    pub indirect: Arc<OwnedBuffer>,
    pub control: Arc<OwnedBuffer>,
    pub view: Arc<OwnedBuffer>,
}
pub(super) struct ParticleBatch {
    pub emitter: crate::canvas_scene::CanvasParticleEmitter,
    pub buffers: ParticleBuffers,
    pub simulation: wgpu::BindGroup,
    pub compact: wgpu::BindGroup,
    pub draw: Vec<wgpu::BindGroup>,
    pub(crate) encoded: Arc<std::sync::atomic::AtomicBool>,
}
pub(super) struct ReadyEmitter {
    pub id: String,
    pub parameters: crate::canvas_scene::CanvasParticleParameters,
    pub clock: super::clock::Clock,
    pub buffers: ParticleBuffers,
    pub staging: Option<DeferredStaging>,
    pub encoded: Arc<std::sync::atomic::AtomicBool>,
}
