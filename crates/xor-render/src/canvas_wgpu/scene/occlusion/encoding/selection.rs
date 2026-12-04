//! GPU identity/material检查生成真正indirect参数；不借CPU可见性或先前frustum结果。
use super::SeedInputBuffers;
use crate::canvas_wgpu::{
    scene::occlusion::{catalog_gpu::SeedResources, pipeline::ProducerPipelines},
    uploads::FrameUploads,
};

pub(super) fn encode(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    uploads: &mut FrameUploads<'_>,
    pipelines: &ProducerPipelines,
    catalog: &SeedResources,
    inputs: SeedInputBuffers<'_>,
    timestamps: Option<wgpu::ComputePassTimestampWrites<'_>>,
) {
    let buffers = [
        &catalog.buffers[0],
        &catalog.buffers[1],
        inputs.references,
        inputs.metadata,
        inputs.materials,
        &catalog.buffers[2],
        &catalog.buffers[3],
        &catalog.buffers[5],
    ];
    let entries: Vec<_> = buffers
        .into_iter()
        .enumerate()
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding: binding as u32,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("HZB selection当前真实对象/材质表"),
        layout: &pipelines.select_layout,
        entries: &entries,
    });
    catalog.retain(uploads, &[0, 1, 2, 3, 5]);
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("HZB seed GPU initialize/select"),
        timestamp_writes: timestamps,
    });
    pass.set_bind_group(0, &group, &[]);
    pass.set_pipeline(&pipelines.initialize);
    pass.dispatch_workgroups((catalog.plan.bins.len() as u32).div_ceil(64), 1, 1);
    pass.set_pipeline(&pipelines.select);
    pass.dispatch_workgroups(catalog.plan.dispatch[0], catalog.plan.dispatch[1], 1);
    if catalog.plan.has_aliases {
        // 真正GPU选择完成后扇出count；来源selected只写一次，旧20B Args布局不变。
        pass.set_pipeline(&pipelines.finalize);
        pass.dispatch_workgroups((catalog.plan.bins.len() as u32).div_ceil(64), 1, 1);
    }
}
