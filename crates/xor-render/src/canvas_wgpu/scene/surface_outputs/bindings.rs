//! 解析BG持有实际输入附件的配对票据；只比较有界真实附件allocation。
use super::super::{targets::AuxiliaryTargets, SceneRenderer};
use crate::canvas::CanvasAuxiliaryOutputs;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

pub(super) struct ResolveBindings {
    pub(super) gpu: wgpu::BindGroup,
    transmission: Option<wgpu::BindGroup>,
    leases: Vec<ResourceLease>,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
}
impl ResolveBindings {
    fn matches(&self, targets: &AuxiliaryTargets, outputs: CanvasAuxiliaryOutputs) -> bool {
        let actual = targets.resource_leases();
        self.outputs == outputs
            && self.temporal_aa == targets.views().predicted_previous_depth_source.is_some()
            && actual.len() == self.leases.len()
            && actual
                .iter()
                .zip(&self.leases)
                .all(|(a, b)| a.same_allocation(b))
    }
    pub(super) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}
impl SceneRenderer {
    /// 主图视口设置之前在同一 HDR 通道内回退透射深度。解析结果保留最前层。
    pub(in crate::canvas_wgpu::scene) fn reopen_transmission(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
    ) -> crate::production::RenderWorkStats {
        let program = self
            .glass
            .program
            .as_ref()
            .and_then(|p| p.reuse.as_ref())
            .expect("透射深度程序已准入");
        let binding = self
            .surface_outputs
            .resolve_bindings
            .as_ref()
            .expect("共享表面已绑定");
        binding.retain(uploads);
        pass.set_pipeline(&program.pipeline);
        pass.set_bind_group(
            0,
            binding.transmission.as_ref().expect("透射标记源已绑定"),
            &[],
        );
        pass.draw(0..3, 0..1);
        let mut work = crate::production::RenderWorkStats {
            pipeline_bind_calls: 1,
            resource_bind_calls: 1,
            ..Default::default()
        };
        work.fullscreen();
        work
    }

    /// 在程序与附件提交后一次装配；encode阶段只读已准备BG，不晚建GPU资源。
    pub(in crate::canvas_wgpu) fn prepare_surface_bindings(&mut self, device: &wgpu::Device) {
        let Some(targets) = self.targets.as_ref().and_then(|t| t.auxiliary.as_ref()) else {
            self.surface_outputs.resolve_bindings = None;
            return;
        };
        let views = targets.views();
        let outputs = outputs(targets);
        let temporal_aa = views.predicted_previous_depth_source.is_some();
        // 只绑定源法线，避免同时采样正在写入的主深度。共享原解析附件租约。
        let mask = self
            .glass
            .program
            .as_ref()
            .and_then(|p| p.reuse.as_ref())
            .zip(views.normal_source);
        if self
            .surface_outputs
            .resolve_bindings
            .as_ref()
            .is_some_and(|b| {
                b.matches(targets, outputs) && b.transmission.is_some() == mask.is_some()
            })
        {
            return;
        }
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(views.depth_source),
        }];
        if let Some(normal) = views.normal_source {
            entries.push(wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(normal),
            });
        }
        if let Some(id) = views.id_source {
            entries.push(wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(id),
            });
        }
        if !targets.direct_history {
            if let Some(motion) = views.motion_source {
                entries.push(wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(motion),
                });
            }
            if let Some(predicted) = views.predicted_previous_depth_source {
                entries.push(wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(predicted),
                });
            }
        }
        let gpu = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor owned nearest surface resolve sources"),
            layout: &self
                .surface_outputs
                .program(outputs, temporal_aa)
                .resolve
                .layout,
            entries: &entries,
        });
        self.surface_outputs.resolve_bindings = Some(ResolveBindings {
            gpu,
            transmission: mask.map(|(p, normal)| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Xor original transmission coverage"),
                    layout: &p.layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(normal),
                    }],
                })
            }),
            leases: targets.resource_leases().to_vec(),
            outputs,
            temporal_aa,
        });
    }
}

pub(super) fn outputs(targets: &AuxiliaryTargets) -> CanvasAuxiliaryOutputs {
    let views = targets.views();
    CanvasAuxiliaryOutputs {
        depth: views.depth_resolved.is_some(),
        normal_roughness: views.normal_resolved.is_some(),
        object_id: views.id_resolved.is_some(),
        motion_vectors: views.motion_resolved.is_some(),
    }
}
