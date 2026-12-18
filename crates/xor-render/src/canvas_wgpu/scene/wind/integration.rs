//! 正常/恢复借同未来mesh；默认无配方没有资源/程序/纹理。
use super::ownership::WindFramePlan;
use crate::canvas_wgpu::{
    scene::{
        resources::{SceneResourcePlan, SceneUpdatePlan},
        SceneMesh, SceneRenderer,
    },
    uploads::FrameUploads,
    views::FrameViewsPlan,
    CanvasRenderError,
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_wind(
        &self,
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        future: &SceneUpdatePlan,
        views: &FrameViewsPlan,
        seconds: f64,
    ) -> Result<WindFramePlan, CanvasRenderError> {
        self.plan_wind_mesh(device, uploads, future.mesh(self), views, seconds)
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_wind(
        &self,
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        future: &SceneResourcePlan,
        views: &FrameViewsPlan,
        seconds: f64,
    ) -> Result<WindFramePlan, CanvasRenderError> {
        self.plan_wind_mesh(device, uploads, future.mesh(), views, seconds)
    }
    fn plan_wind_mesh(
        &self,
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        mesh: &SceneMesh,
        views: &FrameViewsPlan,
        seconds: f64,
    ) -> Result<WindFramePlan, CanvasRenderError> {
        WindFramePlan::new(
            device,
            uploads,
            &self.target_budget,
            &mesh.wind_recipes,
            seconds,
            views.has_renderable_views(),
        )
    }
    pub(in crate::canvas_wgpu) fn commit_scene_wind(
        &mut self,
        device: &wgpu::Device,
        plan: WindFramePlan,
        render: bool,
    ) {
        if !render {
            self.wind.pending = None;
            return;
        }
        self.wind.pending = plan.commit(
            device,
            self.temporal_catalog_epoch(),
            self.temporal_owner().raw_epoch_value(),
        );
        self.mesh.wind_phases = self
            .wind
            .pending
            .as_ref()
            .map_or_else(|| std::sync::Arc::from([]), |c| c.snapshot.entries.clone());
        self.mesh.weather_wind = self
            .wind
            .pending
            .as_ref()
            .is_some_and(|c| c.snapshot.weather_direction.is_some());
        self.wind.bank = self.wind.pending.as_ref().map(|c| c.bank.clone());
        self.wind.bindings.clear();
    }
    pub(in crate::canvas_wgpu::scene) fn prepare_wind_bindings(&mut self, device: &wgpu::Device) {
        let Some(bank) = &self.wind.bank else {
            return;
        };
        let layout = self
            .pipelines
            .wind_uniform_layout()
            .expect("实际Wind族已先整体准入");
        self.wind.bindings = (0..self.mesh.wind_recipes.len())
            .map(|recipe| {
                (0..=super::super::MAX_VIEWPORTS)
                    .map(|slot| {
                        let source = if slot == super::super::MAX_VIEWPORTS {
                            &self.uniform_bind_group
                        } else {
                            self.light_binding(slot)
                        };
                        source.with_wind(device, layout, bank, recipe)
                    })
                    .collect()
            })
            .collect();
    }
}
