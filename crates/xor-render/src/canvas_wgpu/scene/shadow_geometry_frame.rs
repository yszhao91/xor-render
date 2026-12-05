//! CSM数学读未来同版场景与灯；所有Result在Scope/Copy之前，提交只移交。
use super::{
    SceneLighting, SceneRenderer,
    resources::{SceneResourcePlan, SceneUpdatePlan},
    shadow_cascades::FrameShadowGeometryPlan,
    shadow_families::ShadowFamiliesPlan,
};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan},
};

/// 最多16族的获准数学，未来灯只为有效CSM帧持有；不改变默认Single路径。
#[derive(Default)]
pub(in crate::canvas_wgpu) struct ShadowGeometryFramePlan {
    geometry: FrameShadowGeometryPlan,
    lighting: Option<SceneLighting>,
}
impl ShadowGeometryFramePlan {
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.geometry.staging_bytes()
    }
}
impl SceneRenderer {
    /// 稳定帧只借原light值，未来root通过既有计划O1读取，不再扫描对象。
    pub(in crate::canvas_wgpu) fn plan_scene_shadow_geometry(
        &self,
        scene: &SceneUpdatePlan,
        views: &FrameViewsPlan,
        families: &ShadowFamiliesPlan,
        snapshot: &CanvasSceneSnapshot,
        refresh_lighting: bool,
    ) -> Result<ShadowGeometryFramePlan, CanvasRenderError> {
        if !self.config.uses_shadow_cascades() || !views.has_renderable_views() {
            return Ok(ShadowGeometryFramePlan::default());
        }
        let root = scene.future_bounds_root(self);
        let lighting = if refresh_lighting {
            self.future_shadow_lighting(snapshot, root)
        } else {
            self.lighting
        };
        let geometry = self.shadow_geometry.prepare(
            views,
            families,
            lighting,
            root,
            self.config.shadow_cascades,
        )?;
        Ok(ShadowGeometryFramePlan {
            geometry,
            lighting: Some(lighting),
        })
    }
    /// 真正取消恢复只借本次完整未来root，不读取消前派生边界或矩阵。
    pub(in crate::canvas_wgpu::scene) fn plan_full_shadow_geometry(
        &self,
        scene: &SceneResourcePlan,
        views: &FrameViewsPlan,
        families: &ShadowFamiliesPlan,
        snapshot: &CanvasSceneSnapshot,
    ) -> Result<ShadowGeometryFramePlan, CanvasRenderError> {
        if !self.config.uses_shadow_cascades() || !views.has_renderable_views() {
            return Ok(ShadowGeometryFramePlan::default());
        }
        let root = scene.bounds_root();
        let lighting = self.future_shadow_lighting(snapshot, root);
        let geometry = FrameShadowGeometryPlan::default().prepare(
            views,
            families,
            lighting,
            root,
            self.config.shadow_cascades,
        )?;
        Ok(ShadowGeometryFramePlan {
            geometry,
            lighting: Some(lighting),
        })
    }
    fn future_shadow_lighting(
        &self,
        scene: &CanvasSceneSnapshot,
        root: Option<super::bounds::SceneAabb>,
    ) -> SceneLighting {
        let mut lighting = SceneLighting::from_snapshot(scene, root);
        if !self.config.default_directional_light_when_empty
            && !scene
                .lights
                .iter()
                .any(|light| light.enabled && light.intensity > 0.0)
        {
            lighting.directional_radiance = [0.0; 4];
        }
        lighting
    }
    /// 已获准数学随同Scene/灯/资源一次发布；此处没有预算/输入Result。
    pub(in crate::canvas_wgpu) fn commit_shadow_geometry(&mut self, plan: ShadowGeometryFramePlan) {
        self.shadow_geometry = plan.geometry;
        if let Some(lighting) = plan.lighting {
            self.lighting = lighting;
        }
    }
}
