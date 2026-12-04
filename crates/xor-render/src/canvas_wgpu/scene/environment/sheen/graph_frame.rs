//! future真实票据转纯图；未Ready/新source只允许原已收费fallback，不采旧Charlie。
use super::super::{
    EnvironmentFramePlan, EnvironmentState, plan::PlanAction, streaming::CandidateAction,
};
use super::{
    SceneSheenPlan,
    plan::{Action, SheenEnvironmentPlan},
    recipes::SheenRecipeKind,
};
use crate::{
    canvas_scene::EnvironmentMode,
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceLease,
        scene::{SceneFrameGraphPlan, SceneRenderer},
    },
    production::{
        SheenGraphBuffer as B, SheenGraphCook as C, SheenGraphLayout, SheenGraphRecipe as R,
        SheenGraphRecipeKind as K, SheenGraphTexture as T,
    },
};
use std::sync::Arc;
fn add(owners: &mut Vec<ResourceLease>, lease: &ResourceLease) {
    if !owners.iter().any(|old| old.same_allocation(lease)) {
        owners.push(lease.clone());
    }
}
fn texture(t: &super::SheenGraphTexture, owners: &mut Vec<ResourceLease>) -> T {
    add(owners, &t.lease);
    T {
        allocation_id: t.lease.id(),
        logical_bytes: t.lease.bytes(),
        extent: t.extent,
        layers: t.layers,
        mip_count: t.mips,
    }
}
pub(super) fn graph_layout(
    state: &EnvironmentState,
    environment: &EnvironmentFramePlan,
    plan: &SheenEnvironmentPlan,
    demand: bool,
) -> Result<(Arc<SheenGraphLayout>, Vec<ResourceLease>), CanvasRenderError> {
    let mut owners = Vec::new();
    let cook = plan
        .planned_graph()
        .filter(|g| !g.recipes.is_empty())
        .map(|g| {
            add(&mut owners, &g.parameters);
            C {
                source: g.source.as_ref().map(|t| texture(t, &mut owners)),
                cube: g.cube.as_ref().map(|t| texture(t, &mut owners)),
                energy: texture(&g.energy, &mut owners),
                parameters: B {
                    allocation_id: g.parameters.id(),
                    logical_bytes: g.parameters.bytes(),
                },
                recipes: g
                    .recipes
                    .iter()
                    .map(|r| R {
                        kind: if r.kind == SheenRecipeKind::Cube {
                            K::Cube
                        } else {
                            K::Energy
                        },
                        mip: r.mip,
                        face: r.face,
                        origin: r.origin,
                        groups: r.groups,
                        parameter_offset: r.parameter_offset,
                        evaluations: r.evaluations,
                    })
                    .collect(),
            }
        });
    // 同帧新Charlie尚未完成，不能沿current读取旧配对；只有已完成同futureHDR身份才接Main。
    let future_hdr = match &environment.action {
        PlanAction::ReuseHdr { version, .. } => Some(version),
        PlanAction::BoundedIdle { .. } => state.hdr.as_ref().map(|h| &h.version),
        PlanAction::Bounded(b) if b.mode == EnvironmentMode::HdrIbl => {
            if matches!(&b.action, CandidateAction::Promote) {
                state.stream.candidate.as_ref().map(|c| &c.current.version)
            } else {
                state.hdr.as_ref().map(|h| &h.version)
            }
        }
        _ => None,
    };
    let ready_cube = state.sheen.current.as_ref().filter(|s| {
        !matches!(&plan.action, Action::New(_))
            && s.version.completion.is_ready()
            && future_hdr.is_some_and(|h| {
                h.completion.is_ready()
                    && h.version_id == s.version.source_version
                    && h.source == s.version.source
            })
    });
    // 独立EReady先供Direct；HDR未就绪只读原已付黑Cube，不能把旧Cube拼新source。
    let samples = demand
        .then(|| {
            state
                .sheen
                .energy
                .as_ref()
                .filter(|e| e.completion.is_ready())
        })
        .flatten()
        .and_then(|energy| {
            let cube = ready_cube
                .map(|s| &s.version.cube)
                .or_else(|| state.bank.as_ref().map(|b| &b.black))?;
            Some([cube, &energy.binding].map(|b| {
                add(&mut owners, &b.lease);
                T {
                    allocation_id: b.lease.id(),
                    logical_bytes: b.lease.bytes(),
                    extent: [b.texture.width(), b.texture.height()],
                    layers: b.texture.depth_or_array_layers(),
                    mip_count: b.texture.mip_level_count(),
                }
            }))
        });
    Ok((Arc::new(SheenGraphLayout { cook, samples }), owners))
}
impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene) fn sheen_graph_owners_match(
        &self,
        plan: &SceneSheenPlan,
    ) -> bool {
        self.sheen.graph_owners.len() == plan.owners.len()
            && self
                .sheen
                .graph_owners
                .iter()
                .zip(&plan.owners)
                .all(|(a, b)| a.same_allocation(b))
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_sheen_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        sheen: &SceneSheenPlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        if current.sheen_layout() == &sheen.graph
            && self.environment.sheen_graph_owners_match(sheen)
        {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_sheen_resources(config, sheen.graph.clone())
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|_| CanvasRenderError::InvalidEnvironment {
                reason: "Charlie联合帧图无法在业务提交前获准",
            })
    }
}
