//! Uniform接口借同shadow target owner；Single/NoRender不新增或登记纯读。
use super::ShadowFamilyState;
use crate::canvas_wgpu::{
    scene::shadow_cascades::{
        FrameShadowGeometryPlan,
        uniforms::{ShadowUniformLayoutRef, ShadowUniformRef},
    },
    uploads::FrameUploads,
};

impl ShadowFamilyState {
    pub(in crate::canvas_wgpu::scene) fn csm_uniform_ref(
        &self,
        family: u32,
    ) -> Option<ShadowUniformRef<'_>> {
        self.uniforms.as_ref().map(|u| u[0].binding_ref(family))
    }
    pub(in crate::canvas_wgpu::scene) fn selector_uniform_ref(
        &self,
        cascade: u32,
    ) -> Option<ShadowUniformRef<'_>> {
        self.uniforms.as_ref().map(|u| u[1].binding_ref(cascade))
    }
    pub(in crate::canvas_wgpu::scene) fn csm_uniform_layout(
        &self,
    ) -> Option<ShadowUniformLayoutRef<'_>> {
        self.uniforms.as_ref().map(|u| u[0].layout_ref())
    }
    pub(in crate::canvas_wgpu::scene) fn selector_uniform_layout(
        &self,
    ) -> Option<ShadowUniformLayoutRef<'_>> {
        self.uniforms.as_ref().map(|u| u[1].layout_ref())
    }
    /// 诊断完整计费；current_bytes原字段仍只统计实际shadow textures。
    pub(in crate::canvas_wgpu::scene) fn uniform_capacity_bytes(&self) -> u64 {
        self.uniforms.as_ref().map_or(0, |u| {
            u.iter()
                .map(|owner| owner.layout_ref().capacity_bytes())
                .sum()
        })
    }
    /// 调用者只在实际Render执行；空计划不把NoRender旧owner当本帧Copy/Read。
    pub(in crate::canvas_wgpu::scene) fn write_csm_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        geometry: &FrameShadowGeometryPlan,
    ) {
        if geometry.families().is_empty() {
            return;
        }
        self.uniforms
            .as_ref()
            .expect("CSM数学必须消费同次实际Uniform准入")[0]
            .write_csm(encoder, uploads, geometry);
    }
}
