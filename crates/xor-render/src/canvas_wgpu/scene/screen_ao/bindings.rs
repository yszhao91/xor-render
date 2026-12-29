//! 原真实Texture/Uniform与收费凭证配对；稳定帧不重复创建BG。
use super::super::targets::{AttachmentAllocation, AttachmentRole, FrameTargets};
use super::{pipeline::ScreenAoProgram, uniform::ScreenAoUniform, ScreenAoState};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
#[derive(Clone)]
pub(in crate::canvas_wgpu) struct ScreenAoLightingSnapshot {
    view: wgpu::TextureView,
    /// 只持有当前云场候选的纹理及同一份租约，不延长其它时域资源寿命。
    pub(in crate::canvas_wgpu::scene) solar: Option<(wgpu::TextureView, ResourceLease)>,
    pub(in crate::canvas_wgpu::scene) memo: Option<[(wgpu::TextureView, ResourceLease); 3]>,
    lease: ResourceLease,
}
impl ScreenAoLightingSnapshot {
    pub(in crate::canvas_wgpu) fn view(&self) -> &wgpu::TextureView {
        &self.view
    }
    pub(in crate::canvas_wgpu) fn same_resources(&self, other: &Self) -> bool {
        self.view == other.view
            && self.lease.same_allocation(&other.lease)
            && match (&self.memo, &other.memo) {
                (Some(a), Some(b)) => a
                    .iter()
                    .zip(b)
                    .all(|((v, l), (w, m))| v == w && l.same_allocation(m)),
                (None, None) => true,
                _ => false,
            }
            && match (&self.solar, &other.solar) {
                (Some((a, x)), Some((b, y))) => a == b && x.same_allocation(y),
                (None, None) => true,
                _ => false,
            }
    }
    pub(in crate::canvas_wgpu) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.lease.clone());
        for (_, lease) in self.memo.iter().flatten() {
            uploads.retain_frame_resource(lease.clone());
        }
        if let Some((_, lease)) = &self.solar {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}
pub(super) struct ScreenAoBindings {
    pub(super) gather: wgpu::BindGroup,
    pub(super) filter: wgpu::BindGroup,
    pub(super) tile: Option<wgpu::BindGroup>,
    views: [wgpu::TextureView; 4],
    uniform: wgpu::Buffer,
    leases: Vec<ResourceLease>,
}
impl ScreenAoBindings {
    pub(super) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}
fn inputs(targets: &FrameTargets) -> [&AttachmentAllocation; 4] {
    let aux = targets
        .auxiliary
        .as_ref()
        .expect("SSAO同版depth/normal已获准");
    [
        aux.allocation(AttachmentRole::AuxiliaryDepth).unwrap(),
        aux.allocation(AttachmentRole::AuxiliaryNormal).unwrap(),
        targets
            .screen_ao_allocation(AttachmentRole::ScreenAoRaw)
            .unwrap(),
        targets
            .screen_ao_allocation(AttachmentRole::ScreenAoFiltered)
            .unwrap(),
    ]
}
fn create(
    device: &wgpu::Device,
    program: &ScreenAoProgram,
    uniform: &ScreenAoUniform,
    owners: [&AttachmentAllocation; 4],
) -> ScreenAoBindings {
    let group = |layout: &wgpu::BindGroupLayout, filtered: bool, tile: bool| {
        let mut entries = owners[..if filtered { 3 } else { 2 }]
            .iter()
            .enumerate()
            .map(|(binding, o)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource: wgpu::BindingResource::TextureView(o.view()),
            })
            .collect::<Vec<_>>();
        entries.push(wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &uniform.buffer,
                offset: 0,
                size: std::num::NonZeroU64::new(160),
            }),
        });
        if tile {
            entries.push(wgpu::BindGroupEntry {
                binding: 4,
                resource: uniform.scratch.as_ref().unwrap().0.as_entire_binding(),
            });
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor SSAO paired inputs"),
            layout,
            entries: &entries,
        })
    };
    let gather = group(&program.gather_layout, false, false);
    let filter = group(&program.filter_layout, true, false);
    let mut leases = owners.iter().map(|o| o.lease().clone()).collect::<Vec<_>>();
    let tile = uniform.scratch.as_ref().map(|(_, lease)| {
        leases.push(lease.clone());
        group(&program.tile.as_ref().unwrap().layout, true, true)
    });
    leases.push(uniform.lease.clone());
    ScreenAoBindings {
        gather,
        tile,
        filter,
        views: owners.map(|o| o.view().clone()),
        uniform: uniform.buffer.clone(),
        leases,
    }
}
impl ScreenAoState {
    /// 仅实际有效帧在统一程序准备和target commit后装配；不执行晚reserve。
    pub(in crate::canvas_wgpu::scene) fn ensure_bindings(
        &mut self,
        device: &wgpu::Device,
        targets: &FrameTargets,
    ) -> u32 {
        if !targets.screen_ao_enabled() {
            return 0;
        }
        let owners = inputs(targets);
        let uniform = self.uniform.as_ref().expect("SSAO Uniform须先commit");
        if self.bindings.as_ref().is_some_and(|b| {
            b.uniform == uniform.buffer
                && b.views.iter().zip(owners).all(|(v, o)| v == o.view())
                && b.leases.last().unwrap().same_allocation(&uniform.lease)
        }) {
            return 0;
        }
        self.bindings = Some(create(
            device,
            self.program.as_ref().expect("SSAO须预热成功"),
            uniform,
            owners,
        ));
        2 + u32::from(uniform.scratch.is_some())
    }
    pub(in crate::canvas_wgpu::scene) fn lighting_snapshot(
        targets: &FrameTargets,
    ) -> Option<ScreenAoLightingSnapshot> {
        targets
            .screen_ao_allocation(AttachmentRole::ScreenAoFiltered)
            .map(|o| ScreenAoLightingSnapshot {
                view: o.view().clone(),
                solar: None,
                memo: None,
                lease: o.lease().clone(),
            })
    }
}

impl super::super::SceneRenderer {
    /// 固定AO族借用真实结果与同票据；NoRender没有读取，旧持有者仍收费。
    pub(in crate::canvas_wgpu) fn screen_ao_lighting_snapshot(
        &self,
    ) -> Option<ScreenAoLightingSnapshot> {
        self.targets
            .as_ref()
            .and_then(ScreenAoState::lighting_snapshot)
    }
}
