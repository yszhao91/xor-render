//! 版本化Buffer及初始化只保一份算法；观察回调不参与生产语义。
use super::*;
pub(in crate::canvas_wgpu::compute) fn create<'a>(
    device: &wgpu::Device,
    shape: &[super::super::super::request::BufferShape],
    r: impl Into<ShaderResourceInputs<'a>>,
    leases: Vec<ResourceLease>,
    plans: Vec<DeferredStagingPlan>,
    mut observe: impl FnMut(),
) -> (
    Vec<BufferOwner>,
    Vec<Arc<Mutex<crate::canvas_wgpu::uploads::DeferredStaging>>>,
) {
    let r: ShaderResourceInputs<'a> = r.into();
    let mut buffers = Vec::new();
    let mut uploads = Vec::new();
    for ((meta, lease), plan) in shape.iter().zip(leases).zip(plans) {
        let usage = match meta.kind {
            ComputeBufferKind::Uniform => wgpu::BufferUsages::UNIFORM,
            ComputeBufferKind::Storage => wgpu::BufferUsages::STORAGE,
            ComputeBufferKind::Vertex => wgpu::BufferUsages::VERTEX,
            ComputeBufferKind::Index => wgpu::BufferUsages::INDEX,
        };
        observe();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor author Compute versioned buffer"),
            size: meta.physical,
            usage: usage | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        observe();
        let mut staging = plan.commit(device);
        staging.initialize_prefix(&r.buffers[meta.input].initial);
        uploads.push(Arc::new(Mutex::new(staging)));
        buffers.push(BufferOwner {
            slot: meta.slot,
            logical_size: meta.logical,
            buffer,
            lease,
        });
    }
    (buffers, uploads)
}
