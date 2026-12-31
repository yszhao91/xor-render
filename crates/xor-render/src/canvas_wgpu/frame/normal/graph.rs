//! 同一不可变帧计划的联合图装配；流送等新域不能继续堆入常规编码入口。
use crate::canvas_wgpu::{scene::*, views::FrameViewsPlan, CanvasRenderError};
use std::sync::Arc;

/// 只借用已经固定的各域计划；无资源发布、准入或实际命令编码。
pub(super) struct GraphInputs<'a> {
    pub scene: &'a SceneUpdatePlan,
    pub environment: &'a EnvironmentFramePlan,
    pub probes: &'a EnvironmentProbePlan,
    pub occlusion: &'a SceneOcclusionPlan,
    pub lod: &'a SceneLodPlan,
    pub shadows: &'a ShadowFamiliesPlan,
    pub casters: &'a SceneShadowCasterPlan,
    pub materials: &'a Arc<crate::production::MaterialGraphLayout>,
    pub draw_count: &'a SceneDrawCountPlan,
    pub targets: &'a TargetFramePlan,
    pub surface: &'a SceneSurfacePlan,
    pub temporal: &'a SceneTemporalPlan,
    pub light: &'a LightFramePlan,
    pub glass: &'a GlassFramePlan,
    pub sheen: &'a SceneSheenPlan,
    pub skin: &'a SkinningFramePlan,
    pub ao: &'a ScreenAoFramePlan,
    pub local_shadows: &'a LocalShadowFramePlan,
}

pub(super) fn prepare(
    renderer: &SceneRenderer,
    views: &FrameViewsPlan,
    p: GraphInputs<'_>,
) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
    let auxiliary = renderer.plan_auxiliary_graph_layout(
        p.targets,
        views,
        p.surface.identity_graph_buffer(),
    )?;
    let graph = renderer.plan_joint_frame_graph_with_lod(
        p.environment,
        p.probes,
        p.occlusion,
        p.lod,
        p.scene.geometry_layout(renderer),
        p.shadows,
        p.casters,
        p.materials,
        p.draw_count.graph_layout(),
        &auxiliary,
    )?;
    let graph = renderer.plan_temporal_frame_graph(
        graph,
        p.temporal,
        renderer.plan_temporal_color_sources(p.targets),
    )?;
    let graph = renderer.plan_local_light_frame_graph(graph, p.light)?;
    let sources = renderer.plan_glass_sources(p.targets, p.glass.graph_layout().enabled());
    let graph = renderer.plan_glass_frame_graph(graph, p.glass, sources)?;
    let graph = renderer.plan_sheen_frame_graph(graph, p.sheen)?;
    let skin = p
        .skin
        .graph_layout(|slot| p.scene.skin_rest_lease(renderer, slot).clone())?;
    let graph = renderer.plan_skinning_frame_graph(graph, skin)?;
    let ao = renderer.plan_screen_ao_graph_layout(p.ao, p.targets, views, &auxiliary)?;
    let graph = renderer.plan_screen_ao_frame_graph(graph, ao)?;
    let graph = renderer.plan_local_shadow_frame_graph(graph, p.local_shadows)?;
    renderer.plan_terrain_frame_graph(graph, p.lod)
}

/// 冷材质目录沿同版资产/驻留计划配对，不在常规入口叠加第二装配算法。
pub(super) fn material_layout(
    renderer: &SceneRenderer,
    scene: &SceneUpdatePlan,
    textures: Option<&super::planning::AssetUpdatePlan>,
) -> Arc<crate::production::MaterialGraphLayout> {
    let layout = textures.map_or_else(
        || renderer.current_texture_graph_layout(),
        super::planning::AssetUpdatePlan::texture_graph_layout,
    );
    let layout = if let Some(plan) = textures {
        scene.material_graph_layout_with_statistics(
            renderer,
            layout,
            plan.normal_statistics_graph_layout(),
            plan.normal_statistics_enabled(),
        )
    } else {
        scene.material_graph_layout(renderer, layout)
    };
    let physical = textures.map_or_else(
        || renderer.current_texture_physical_graph_plan(),
        super::planning::AssetUpdatePlan::physical_graph_plan,
    );
    let layout = renderer.plan_material_physical_graph_layout(layout, physical);
    scene.material_control_graph(renderer, layout, textures.is_some())
}
