//! BG从已获准private input/candidate装配；持原owner，不能借取消颜色当baseline。
use super::super::super::{temporal::TemporalColorBindingsSnapshot, SceneRenderer};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::num::NonZeroU64;

pub(super) struct TemporalAaBindings {
    pub(super) clouds: Option<wgpu::BindGroup>,
    pub(super) cloud_history: Option<wgpu::BindGroup>,
    pub(super) gpu: wgpu::BindGroup,
    pub(super) color: TemporalColorBindingsSnapshot,
    leases: Vec<ResourceLease>,
}
impl TemporalAaBindings {
    pub(super) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        self.color.retain_read(uploads);
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}
impl SceneRenderer {
    /// 正常/恢复已联合准入并commit immutable候选后调用；NoRender由Root跳过。
    pub(in crate::canvas_wgpu) fn prepare_temporal_aa_bindings(&mut self, device: &wgpu::Device) {
        let Some(color) = self.temporal_color_bindings().cloned() else {
            self.temporal_aa.bindings = None;
            return;
        };
        let targets = self.targets.as_ref().expect("真实TAA目录须同版主附件");
        let auxiliary = targets
            .auxiliary
            .as_ref()
            .expect("TAA须有有效深度/ID/motion");
        let views = auxiliary.views();
        let inputs = [
            &targets.hdr,
            views.depth_resolved.unwrap(),
            views.id_resolved.unwrap(),
            views.motion_resolved.unwrap(),
            views.predicted_previous_depth_resolved.unwrap(),
            color.color_input().1,
            color.depth_input().1,
            color.id_input().1,
            targets.reactive_view().expect("TAA须实际reactive atlas"),
            color.reactive_input().1,
        ];
        let mut entries: Vec<_> = inputs
            .into_iter()
            .enumerate()
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: 10,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: color.late_uniform(),
                offset: 0,
                size: NonZeroU64::new(256),
            }),
        });
        if self.temporal_aa.ssil {
            entries.push(wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::TextureView(
                    views
                        .normal_resolved
                        .expect("间接光必须有同帧已解析的法线和粗糙度"),
                ),
            });
        }
        let gpu = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor immutable HDR temporal inputs"),
            layout: &self
                .temporal_aa
                .program
                .as_ref()
                .expect("TAA程序已先发布")
                .layout,
            entries: &entries,
        });
        let clouds = &self.temporal_aa.program.as_ref().unwrap().clouds;
        self.temporal_aa.bindings = Some(TemporalAaBindings {
            cloud_history: super::cloud_history::bind(
                device,
                clouds.history.as_ref(),
                &clouds.sampler,
                &color,
            ),
            gpu,
            clouds: color.clouds.then(|| {
                self.temporal_aa
                    .program
                    .as_ref()
                    .unwrap()
                    .clouds
                    .bind(device, color.cloud_target().0)
            }),
            color,
            leases: targets.resource_leases().to_vec(),
        });
    }
}
