//! HDR Bloom、色调映射与可选空间AA装配；实现分别归属子模块。
pub(in crate::canvas_wgpu) mod author;
mod bindings;
mod encoding;
mod initialization;
mod params;
mod shader;
mod temporal_aa;
#[cfg(test)]
mod tests;
mod uniform;

pub(in crate::canvas_wgpu) use temporal_aa::{PreparedTemporalAaProgram, TemporalAaState};

use params::PostParams;

pub(super) struct PostBindings {
    extract: wgpu::BindGroup,
    horizontal: wgpu::BindGroup,
    vertical: wgpu::BindGroup,
    tonemap: wgpu::BindGroup,
    aa: Option<wgpu::BindGroup>,
    perceptual: Option<wgpu::TextureView>,
    /// 实际BG强引用Uniform；旧目录最后释放前必须保留原计费票据。
    uniform_lease: crate::canvas_wgpu::resource_budget::ResourceLease,
    /// 候选HDR只读同一提交族；旧Post BG不能让取消版本提早退费。
    temporal_color: Option<super::temporal::TemporalColorBindingsSnapshot>,
    author_color: Option<std::sync::Arc<super::targets::AttachmentAllocation>>,
}

pub(super) struct PostProcessor {
    debug_view: crate::production::DebugViewMode,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    uniform_stride: u32,
    extract: wgpu::RenderPipeline,
    horizontal: wgpu::RenderPipeline,
    vertical: wgpu::RenderPipeline,
    tonemap: wgpu::RenderPipeline,
    tonemap_perceptual: Option<wgpu::RenderPipeline>,
    spatial_aa: Option<wgpu::RenderPipeline>,
    uniform_lease: crate::canvas_wgpu::resource_budget::ResourceLease,
}
