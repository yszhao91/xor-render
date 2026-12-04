//! 程序需求借实际未来批次与影图；NoRender无资源或PSO。
use super::programs::WindProgramDemand;
use crate::canvas_wgpu::{
    scene::{SceneMesh, SceneRenderer},
    views::FrameViewsPlan,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn wind_program_demand(
        &self,
        mesh: &SceneMesh,
        views: &FrameViewsPlan,
        shadow: bool,
        local: bool,
        style: crate::canvas_scene::CanvasDisplayStyle,
    ) -> WindProgramDemand {
        let active = views.has_renderable_views() && !mesh.wind_recipes.is_empty();
        let caster = active
            && mesh.batches.iter().any(|b| {
                b.wind_recipe.is_some()
                    && b.casts_shadow
                    && b.material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend
            });
        let visible = self.pipelines.visible.is_some();
        WindProgramDemand {
            active,
            directional: caster && shadow,
            directional_visible: caster && shadow && visible,
            local: caster && local,
            local_visible: caster && local && visible,
            edges: active
                && !mesh.edge_batches.is_empty()
                && views.views().iter().any(|v| {
                    v.profile != crate::canvas::RenderCanvasProfile::Game
                        && (style != crate::canvas_scene::CanvasDisplayStyle::Shaded
                            || (v.highlight_interactions() && mesh.has_highlight_edges()))
                }),
        }
    }
}

impl crate::canvas_wgpu::scene::resources::SceneUpdatePlan {
    /// 帧层只获得需求摘要；未来场景几何与配置仍由场景层封装。
    pub(in crate::canvas_wgpu) fn wind_program_demand(
        &self,
        current: &SceneRenderer,
        views: &FrameViewsPlan,
        local: bool,
        style: crate::canvas_scene::CanvasDisplayStyle,
    ) -> WindProgramDemand {
        current.wind_program_demand(
            self.mesh(current),
            views,
            current.config.shadows_enabled(),
            local,
            style,
        )
    }
}
impl crate::canvas_wgpu::scene::resources::SceneResourcePlan {
    /// 恢复需求仅借已获准的未来场景，禁止帧层直接访问私有 Mesh。
    pub(in crate::canvas_wgpu) fn wind_program_demand(
        &self,
        current: &SceneRenderer,
        views: &FrameViewsPlan,
        local: bool,
        style: crate::canvas_scene::CanvasDisplayStyle,
    ) -> WindProgramDemand {
        current.wind_program_demand(
            self.mesh(),
            views,
            current.config.shadows_enabled(),
            local,
            style,
        )
    }
}
