//! 计划与实际owner完整配对；后续取消Drop只释放尚未消费的新票据。
use super::{ShadowUniformLayout, ShadowUniformLayoutRef, ShadowUniformRef};
use crate::canvas_wgpu::scene::shadow_cascades::FrameShadowGeometryPlan;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene) struct ShadowUniforms {
    pub(super) buffer: wgpu::Buffer,
    pub(super) layout: ShadowUniformLayout,
    // raw Buffer及其Clone先退役，票据最后退款。
    pub(super) lease: ResourceLease,
}
#[derive(Debug)]
pub(in crate::canvas_wgpu::scene) enum ShadowUniformPlan {
    Reuse(ShadowUniforms),
    Create {
        layout: ShadowUniformLayout,
        lease: ResourceLease,
    },
}
impl ShadowUniformPlan {
    pub(in crate::canvas_wgpu::scene) fn layout_ref(&self) -> ShadowUniformLayoutRef<'_> {
        match self {
            Self::Reuse(owner) => owner.layout_ref(),
            Self::Create { layout, lease } => ShadowUniformLayoutRef { layout, lease },
        }
    }
}
impl ShadowUniforms {
    pub(in crate::canvas_wgpu::scene) fn matches(&self, layout: ShadowUniformLayout) -> bool {
        self.layout == layout
    }
    pub(in crate::canvas_wgpu::scene) fn layout_ref(&self) -> ShadowUniformLayoutRef<'_> {
        ShadowUniformLayoutRef {
            layout: &self.layout,
            lease: &self.lease,
        }
    }
    pub(in crate::canvas_wgpu::scene) fn binding_ref(&self, row: u32) -> ShadowUniformRef<'_> {
        let offset = self.layout.offset(row);
        ShadowUniformRef {
            owner: self,
            offset,
        }
    }
    /// 一族一行实际400B；与既有Uniform相同Copy日志/取消Replay寿命。
    pub(in crate::canvas_wgpu::scene) fn write_csm(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        geometry: &FrameShadowGeometryPlan,
    ) {
        assert_eq!(self.layout.binding_size(), 400);
        assert_eq!(geometry.families().len(), self.layout.rows as usize);
        uploads.retain_resource(self.lease.clone());
        for family in geometry.families() {
            uploads.write(
                encoder,
                &self.buffer,
                u64::from(self.layout.offset(family.family_slot)),
                bytemuck::bytes_of(&family.params),
            );
        }
    }
}
