//! 独立previous输入在提交Prelude中写入；BG/命令保持相同资源票据。
use super::super::{SceneRenderer, temporal::TemporalBindingsSnapshot};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::num::NonZeroU64;

pub(super) struct MotionBindings {
    gpu: wgpu::BindGroup,
    temporal: TemporalBindingsSnapshot,
    leases: Vec<ResourceLease>,
}
impl MotionBindings {
    pub(super) fn bind(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
        slot: u32,
    ) {
        self.temporal.retain_read(uploads);
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
        pass.set_bind_group(2, &self.gpu, &[self.temporal.view_offset(slot)]);
    }
}
#[cfg(test)]
impl super::SurfaceOutputState {
    /// 只克隆实际BG配对的输入owner，不创建观察资源或伪造previous。
    pub(in crate::canvas_wgpu::scene) fn test_motion_inputs(
        &self,
    ) -> Option<TemporalBindingsSnapshot> {
        self.motion_bindings
            .as_ref()
            .map(|bindings| bindings.temporal.clone())
    }
}
impl SceneRenderer {
    /// temporal与同版LOD/ID已提交后装配；实际motion输入每帧独立，不能借旧BG。
    pub(in crate::canvas_wgpu) fn prepare_surface_motion_bindings(
        &mut self,
        device: &wgpu::Device,
    ) {
        let Some(targets) = self.targets.as_ref().and_then(|t| t.auxiliary.as_ref()) else {
            self.surface_outputs.motion_bindings = None;
            return;
        };
        let outputs = super::bindings::outputs(targets);
        if !outputs.motion_vectors {
            self.surface_outputs.motion_bindings = None;
            return;
        }
        let temporal = self
            .temporal_bindings()
            .expect("运动请求须已获准独立previous输入")
            .clone();
        // 同版future source域已纯准入；这里仅核实际安装，不能以OOB输出零掩盖装配错误。
        assert_eq!(temporal.source_count() as usize, self.mesh.instances.len());
        let mut leases = Vec::new();
        let selected = if let Some(lod) = &self.lod {
            let (buffer, lease, _) = lod.temporal_selected();
            leases.push(lease.clone());
            buffer
        } else {
            // has_lod=false不读取；复借已付费previous Buffer，禁止额外空dummy。
            temporal.previous_input()
        };
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 10,
                resource: temporal.previous_input().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: temporal.view_uniform(),
                    offset: 0,
                    size: NonZeroU64::new(super::motion_layout::VIEW_SIZE),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 12,
                resource: selected.as_entire_binding(),
            },
        ];
        if outputs.object_id && self.pipelines.storage_instances {
            let (buffer, lease) = self
                .surface_identity
                .as_ref()
                .expect("同版实际ID目录")
                .storage_input()
                .expect("Storage实例须用Storage身份输入");
            leases.push(lease.clone());
            entries.insert(
                0,
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: buffer.as_entire_binding(),
                },
            );
        }
        let gpu = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor owned submitted previous surface inputs"),
            layout: self
                .surface_outputs
                .program(
                    outputs,
                    targets.views().predicted_previous_depth_source.is_some(),
                )
                .producer
                .motion_layout
                .as_ref()
                .expect("motion程序须先获准并发布"),
            entries: &entries,
        });
        self.surface_outputs.motion_bindings = Some(MotionBindings {
            gpu,
            temporal,
            leases,
        });
    }
}
