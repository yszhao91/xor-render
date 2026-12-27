//! caster域在Scene/Scope/Copy提交前准入；Render/Direct与NoRender分开。
use super::{
    shadow_cascades::ShadowSliceKey,
    shadow_casters::{ShadowCasterPlan, ShadowCasterRouteInput},
    SceneRenderer,
};
use crate::{
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan, CanvasRenderError},
    production::ShadowCasterGraphLayout,
};
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct SceneShadowCasterPlan {
    inner: Option<ShadowCasterPlan>,
    layout: Arc<ShadowCasterGraphLayout>,
}
impl SceneShadowCasterPlan {
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(ShadowCasterPlan::needs_program)
    }
    pub(in crate::canvas_wgpu) fn graph_layout(&self) -> &Arc<ShadowCasterGraphLayout> {
        &self.layout
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.inner
            .as_ref()
            .map_or(0, ShadowCasterPlan::staging_bytes)
    }
}

impl SceneRenderer {
    /// 只读未来布局/计数；budget拒绝时不改变当前目录、脏标记或身份scope。
    pub(in crate::canvas_wgpu) fn plan_scene_shadow_casters(
        &self,
        device: &wgpu::Device,
        scene: &super::resources::SceneUpdatePlan,
        views: &FrameViewsPlan,
        families: &super::shadow_families::ShadowFamiliesPlan,
    ) -> Result<SceneShadowCasterPlan, CanvasRenderError> {
        self.plan_shadow_caster_mesh(
            device,
            scene.mesh(self),
            scene.shadow_caster_opt_in_count(self),
            scene.catalog_changed(),
            views,
            families,
        )
    }
    /// 恢复使用权威新mesh，不能复用取消前目录；旧owner仍同原账本收费。
    pub(in crate::canvas_wgpu::scene) fn plan_shadow_caster_mesh(
        &self,
        device: &wgpu::Device,
        mesh: &super::SceneMesh,
        opt_in_count: usize,
        rebuild: bool,
        views: &FrameViewsPlan,
        families: &super::shadow_families::ShadowFamiliesPlan,
    ) -> Result<SceneShadowCasterPlan, CanvasRenderError> {
        if !views.has_renderable_views() {
            return Ok(SceneShadowCasterPlan {
                inner: None,
                layout: Arc::default(),
            });
        }
        let inner = if !self.config.shadows_enabled()
            || !self.config.gpu_visibility
            || !self.shadow_casters_enabled
            || (opt_in_count == 0 && !self.config.uses_shadow_cascades())
        {
            ShadowCasterPlan::Direct
        } else {
            ShadowCasterPlan::prepare(
                &device.limits(),
                mesh,
                families.layout_key().len() as u32,
                families.cascade_count(),
                self.shadow_casters.as_ref(),
                &self.visibility_budget,
                self.indirect_index_mode,
                rebuild,
            )?
        };
        let layout = inner.graph_layout(self.shadow_casters.as_ref()).clone();
        Ok(SceneShadowCasterPlan {
            inner: Some(inner),
            layout,
        })
    }
    /// 只消费已经获准计划，不能在此重新reserve或降低算法政策。
    pub(in crate::canvas_wgpu) fn commit_shadow_casters(
        &mut self,
        _device: &wgpu::Device,
        plan: SceneShadowCasterPlan,
    ) {
        self.shadow_casters_active = plan.layout.enabled();
        if let Some(plan) = plan.inner {
            plan.commit(self.caster_program.as_ref(), &mut self.shadow_casters);
        } else {
            // 无视口也会提交新mesh；同计数不能证明旧catalog仍指向相同几何。
            // 当前owner失效后，已编码旧host仍以配对租约保留费用。
            self.shadow_casters = None;
        }
    }
    /// 与Shadow raster相同代表view和实际lightVP；不沿主相机/LOD输出取参数。
    pub(super) fn shadow_caster_inputs(
        &self,
        views: &FrameViewsPlan,
    ) -> Vec<ShadowCasterRouteInput> {
        if !self.shadow_casters_active {
            return Vec::new();
        }
        if self.config.uses_shadow_cascades() {
            return self.shadow_geometry.caster_routes().collect();
        }
        self.shadow_families
            .families()
            .enumerate()
            .map(|(slot, family)| {
                let view = views
                    .views()
                    .iter()
                    .find(|v| v.output_slot == family.representative_view)
                    .expect("已获准ShadowFamily必须有当前代表view");
                let (_, matrix) = self.lighting.resolved_view_directional(view.camera);
                ShadowCasterRouteInput {
                    selection: Default::default(),
                    receiver: [0; 4],
                    key: ShadowSliceKey {
                        family_slot: slot as u32,
                        cascade_index: 0,
                    },
                    light_view_projection: super::view_params::columns(matrix),
                    camera_mask: view.cull_mask,
                    caster_mask: self.lighting.directional_shadow_caster_mask,
                }
            })
            .collect()
    }
    pub(super) fn encode_shadow_caster_selection(
        &self,
        target: &mut crate::canvas_wgpu::WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
        inputs: &[ShadowCasterRouteInput],
    ) -> crate::production::RenderWorkStats {
        self.shadow_casters
            .as_ref()
            .filter(|_| self.shadow_casters_active)
            .expect("实际producer帧图必须来自同一次caster准入")
            .encode(
                target.device,
                target.encoder,
                uploads,
                &self.instance_buffers,
                inputs,
            )
    }
}
