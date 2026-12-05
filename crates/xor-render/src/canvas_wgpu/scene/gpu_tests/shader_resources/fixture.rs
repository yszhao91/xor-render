//! 预付字节/PSO票据后才建真实资源；显式BGL不借auto-layout或额外Device特性。
use super::super::shader_module::language_support::FrameHold;
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};
use crate::canvas_wgpu::scene::material_programs::ProgramCapacityLease;
use std::sync::{atomic::AtomicU64, Arc};
use wgpu::util::DeviceExt;
use xor_gpu::GpuContext;

pub(super) const ROW: u32 = 256;
pub(super) const PREFIX: u64 = 256;
pub(super) const GUARD: u32 = 0x6a09_e667;
pub(super) enum Pipeline {
    Graphics(wgpu::RenderPipeline),
    Compute(wgpu::ComputePipeline),
}
pub(super) struct Owner {
    pub pipeline: Pipeline,
    pub textures: Vec<wgpu::Texture>,
    pub buffers: Vec<wgpu::Buffer>,
    pub leases: Vec<ResourceLease>,
    pub capacity: ProgramCapacityLease,
    pub context: Arc<GpuContext>,
    pub submitted: AtomicU64,
}
impl FrameHold for Owner {
    fn context(&self) -> &Arc<GpuContext> {
        &self.context
    }
    fn submitted(&self) -> &AtomicU64 {
        &self.submitted
    }
}
pub(super) fn reserve(budget: &ResourceBudget, sizes: &[u64]) -> Vec<ResourceLease> {
    let mut reservation = budget.reserve(sizes.iter().sum()).unwrap();
    sizes
        .iter()
        .map(|&n| reservation.lease(n).unwrap())
        .collect()
}
pub(super) fn texture(
    context: &GpuContext,
    format: wgpu::TextureFormat,
    size: [u32; 3],
    dimension: wgpu::TextureDimension,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    assert!(
        context
            .format_features(format)
            .allowed_usages
            .contains(usage),
        "实际已请求Device格式资格不足：{format:?} {usage:?}"
    );
    context.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("作者资源GPU门实际纹理"),
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format,
        usage,
        view_formats: &[],
    })
}
pub(super) fn extent([width, height, depth_or_array_layers]: [u32; 3]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers,
    }
}
pub(super) fn buffer(context: &GpuContext, data: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    context
        .device()
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("已付费作者资源上传/读回"),
            contents: data,
            usage,
        })
}
pub(super) fn padded(data: &[u8], [width, height, depth]: [u32; 3], bpp: u32) -> Vec<u8> {
    let tight = (width * bpp) as usize;
    assert!(tight <= ROW as usize);
    assert_eq!(data.len(), tight * (height * depth) as usize);
    let mut result = vec![0; (ROW * height * depth) as usize];
    for row in 0..(height * depth) as usize {
        result[row * ROW as usize..row * ROW as usize + tight]
            .copy_from_slice(&data[row * tight..(row + 1) * tight]);
    }
    result
}
pub(super) fn readback_initial(height: u32) -> Vec<u8> {
    GUARD
        .to_le_bytes()
        .repeat((PREFIX * 2 + u64::from(ROW * height)) as usize / 4)
}
pub(super) fn readback(context: &GpuContext, height: u32) -> wgpu::Buffer {
    buffer(
        context,
        &readback_initial(height),
        wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    )
}
pub(super) fn sampled(
    binding: u32,
    dimension: wgpu::TextureViewDimension,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: dimension,
            multisampled: false,
        },
        count: None,
    }
}
