//! 4×覆盖明确max解析；硬件平均会稀释仅一个sample的真实透明/线覆盖。
use super::super::{SceneRenderer, post_pipeline::set_viewport, targets::FrameTargets};
use crate::{
    canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads, views::FrameViewsPlan},
    production::RenderWorkStats,
};

pub(super) struct ReactiveResolve {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}
pub(super) struct ReactiveBindings {
    gpu: wgpu::BindGroup,
    leases: Vec<ResourceLease>,
}
pub(super) fn create(device: &wgpu::Device) -> ReactiveResolve {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor reactive max resolve input"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: true,
            },
            count: None,
        }],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor reactive MSAA max resolve"),
        source: wgpu::ShaderSource::Wgsl(include_str!("max_resolve.wgsl").into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor reactive max resolve layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Xor reactive MSAA max resolve"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_reactive_resolve"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_reactive_resolve"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    ReactiveResolve { layout, pipeline }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn prepare_temporal_reactive_bindings(
        &mut self,
        device: &wgpu::Device,
    ) {
        let Some(targets) = self.targets.as_ref() else {
            self.temporal_reactive.bindings = None;
            return;
        };
        let Some(source) = targets.reactive_views().filter(|v| v.sample_count > 1) else {
            self.temporal_reactive.bindings = None;
            return;
        };
        if self.temporal_reactive.bindings.as_ref().is_some_and(|old| {
            old.leases.len() == targets.resource_leases().len()
                && old
                    .leases
                    .iter()
                    .zip(targets.resource_leases())
                    .all(|(a, b)| a.allocation_identity() == b.allocation_identity())
        }) {
            return;
        }
        let resolve = self
            .temporal_reactive
            .program
            .as_ref()
            .and_then(|p| p.resolve.as_ref())
            .expect("4×反应解析程序已同帧准入");
        let gpu = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor immutable reactive source reader"),
            layout: &resolve.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(source.source),
            }],
        });
        self.temporal_reactive.bindings = Some(ReactiveBindings {
            gpu,
            leases: targets.resource_leases().to_vec(),
        });
    }
    pub(in crate::canvas_wgpu::scene) fn resolve_temporal_reactive(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        let Some(source) = targets.reactive_views() else {
            return Default::default();
        };
        let Some(output) = source.resolved else {
            return Default::default();
        };
        let program = self
            .temporal_reactive
            .program
            .as_ref()
            .and_then(|p| p.resolve.as_ref())
            .expect("真实max解析PSO");
        let bindings = self
            .temporal_reactive
            .bindings
            .as_ref()
            .expect("同版源票据BG");
        for lease in &bindings.leases {
            uploads.retain_frame_resource(lease.clone());
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor reactive explicit MSAA maximum"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&program.pipeline);
        pass.set_bind_group(0, &bindings.gpu, &[]);
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            resource_bind_calls: 1,
            ..Default::default()
        };
        for view in views.views().iter().filter(|v| v.temporal_aa) {
            set_viewport(&mut pass, view.rect);
            pass.draw(0..3, 0..1);
            work.fullscreen();
        }
        work
    }
}
