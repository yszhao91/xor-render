//! Storage真实gather与Attributes原144B Copy；捕获独立于取消上传重放。
use super::snapshot::MotionCandidate;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct TemporalCaptureProgram {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}
pub(super) fn source() -> String {
    [
        include_str!("../shaders/object_metadata.wgsl"),
        include_str!("capture.wgsl"),
    ]
    .join("\n")
}
impl TemporalCaptureProgram {
    pub(super) fn new(device: &wgpu::Device) -> Arc<Self> {
        let entries: Vec<_> = (0..6)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: if binding == 5 {
                        wgpu::BufferBindingType::Uniform
                    } else {
                        wgpu::BufferBindingType::Storage {
                            read_only: binding != 4,
                        }
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor immutable temporal capture layout"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor temporal capture pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor actual temporal source capture"),
            source: wgpu::ShaderSource::Wgsl(source().into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Xor temporal immutable capture"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("capture_sources"),
            compilation_options: Default::default(),
            cache: None,
        });
        Arc::new(Self { layout, pipeline })
    }
    pub(super) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        candidate: &MotionCandidate,
        sources: [&wgpu::Buffer; 3],
        selected: &wgpu::Buffer,
    ) {
        let buffers = [
            sources[0],
            sources[1],
            sources[2],
            selected,
            &candidate.snapshot.rows.buffer,
            &candidate
                .capture
                .as_ref()
                .expect("Storage capture参数获准")
                .buffer,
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
            label: Some("Xor frame-owned capture source bindings"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor immutable submitted-candidate capture"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(
            candidate.layout.dispatch[0],
            candidate.layout.dispatch[1],
            1,
        );
    }
}
pub(super) fn retain_capture(
    candidate: &MotionCandidate,
    encoder: &mut wgpu::CommandEncoder,
    reads: Vec<ResourceLease>,
) {
    // 原command的实际读/写者持票据；取消Drop也正确释放，绝不登记到replay journal。
    let owners = (
        candidate.snapshot.rows.clone(),
        candidate.bindings.clone(),
        candidate.capture.clone(),
        reads,
    );
    xor_gpu::on_encoder_work_done(encoder, move || drop(owners));
}
