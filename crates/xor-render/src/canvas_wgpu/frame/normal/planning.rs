//! 资产修订与质量请求分流；质量-only不克隆网格库、不冷重建场景。
use super::super::SceneFrame;
use crate::canvas_wgpu::scene::AssetUploadPlan;
use crate::canvas_wgpu::scene::{LightmapFramePlan, LightmapSceneInputs};
use crate::canvas_wgpu::{
    scene::{elapsed_ns, MaterialTextureUploadPlan, SceneUpdatePlan, SceneUpdateRequest},
    CanvasRenderError,
};
use web_time::Instant;

pub(super) enum AssetUpdatePlan {
    Assets(Box<AssetUploadPlan>),
    Residency(Box<MaterialTextureUploadPlan>),
}
impl AssetUpdatePlan {
    pub(super) fn physical_graph_plan(
        &self,
    ) -> &crate::canvas_wgpu::scene::TexturePhysicalGraphPlan {
        match self {
            Self::Assets(plan) => plan.physical_graph_plan(),
            Self::Residency(plan) => plan.physical_graph_plan(),
        }
    }
    pub(super) fn texture_graph_layout(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphTexture]> {
        match self {
            Self::Assets(plan) => plan.texture_graph_layout(),
            Self::Residency(plan) => plan.texture_graph_layout(),
        }
    }
    pub(super) fn normal_statistics_graph_layout(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphNormalMoment]> {
        match self {
            Self::Assets(p) => p.normal_statistics_graph_layout(),
            Self::Residency(p) => p.normal_statistics_graph_layout(),
        }
    }
    pub(super) fn normal_statistics_enabled(&self) -> bool {
        match self {
            Self::Assets(p) => p.normal_statistics_enabled(),
            Self::Residency(p) => p.normal_statistics_enabled(),
        }
    }
    pub(super) fn staging_bytes(&self) -> u64 {
        match self {
            Self::Assets(plan) => plan.staging_bytes(),
            Self::Residency(plan) => plan.staging_bytes(),
        }
    }
}

pub(super) fn plan(
    frame: &SceneFrame<'_>,
    device: &wgpu::Device,
    max_chunk: u64,
    views: &crate::canvas_wgpu::views::FrameViewsPlan,
) -> Result<
    (
        Option<AssetUpdatePlan>,
        SceneUpdatePlan,
        u64,
        LightmapFramePlan,
    ),
    CanvasRenderError,
> {
    let lm_inputs = LightmapSceneInputs {
        assets: frame.assets,
        source: frame.lightmap_source,
        views,
    };
    let started = (*frame.assets_dirty || *frame.texture_residency_dirty).then(Instant::now);
    if *frame.assets_dirty {
        let assets = frame.renderer.plan_asset_upload_with_rebuild(
            frame.assets,
            device,
            max_chunk,
            false,
        )?;
        let (resources, receivers) = frame.renderer.plan_asset_lightmap_scene_resources(
            device,
            frame.snapshot,
            frame.gizmo_mode,
            &assets,
            crate::canvas_wgpu::scene::SceneResourceBase::Current,
            lm_inputs,
        )?;
        let mut scene = SceneUpdatePlan::from_full(resources);
        let lightmap_started = Instant::now();
        let gpu = views
            .has_renderable_views()
            .then(|| {
                frame.renderer.plan_lightmap_textures(
                    device,
                    frame.assets,
                    &receivers,
                    crate::canvas_wgpu::scene::TexturePlanMode::Normal,
                    max_chunk,
                )
            })
            .transpose()?;
        if let Some(timings) = scene.full_preflight_timings_mut() {
            timings.lightmap_textures_ns = elapsed_ns(lightmap_started);
        }
        return Ok((
            Some(AssetUpdatePlan::Assets(Box::new(assets))),
            scene,
            elapsed_ns(started.unwrap()),
            LightmapFramePlan {
                receivers: Some(receivers),
                gpu,
                source: frame.lightmap_source,
            },
        ));
    }
    let texture_started = (*frame.texture_residency_dirty).then(Instant::now);
    let textures = (*frame.texture_residency_dirty)
        .then(|| {
            frame
                .renderer
                .plan_material_texture_upload(frame.assets, device, max_chunk)
        })
        .transpose()?;
    let texture_cpu_ns = texture_started.map_or(0, elapsed_ns);
    let request = if *frame.scene_dirty {
        SceneUpdateRequest::Full
    } else if !frame.pending_instances.is_empty() {
        SceneUpdateRequest::Delta(&*frame.pending_instances)
    } else {
        SceneUpdateRequest::Clean
    };
    let (mut scene, receivers) = frame.renderer.plan_scene_update_lightmapped(
        device,
        frame.snapshot,
        frame.gizmo_mode,
        request,
        textures
            .as_ref()
            .map(MaterialTextureUploadPlan::quality_view),
        Some(lm_inputs),
    )?;
    let lightmap_started = Instant::now();
    let gpu = receivers
        .as_ref()
        .filter(|_| views.has_renderable_views())
        .map(|r| {
            frame.renderer.plan_lightmap_textures(
                device,
                frame.assets,
                r,
                crate::canvas_wgpu::scene::TexturePlanMode::Normal,
                max_chunk,
            )
        })
        .transpose()?;
    let lightmap_cpu_ns = elapsed_ns(lightmap_started);
    let full = if let Some(timings) = scene.full_preflight_timings_mut() {
        timings.lightmap_textures_ns = lightmap_cpu_ns;
        timings.asset_textures_ns = texture_cpu_ns;
        true
    } else {
        false
    };
    let elapsed = started.map_or_else(
        || {
            // 原无资产Full只含Scene计划，实际后续Lightmap准备不可记作负余量。
            if full {
                scene.planning_cpu_ns().saturating_add(lightmap_cpu_ns)
            } else {
                scene.planning_cpu_ns()
            }
        },
        elapsed_ns,
    );
    Ok((
        textures.map(|plan| AssetUpdatePlan::Residency(Box::new(plan))),
        scene,
        elapsed,
        LightmapFramePlan {
            receivers,
            gpu,
            source: frame.lightmap_source,
        },
    ))
}

/// 联合预算/身份准入之后消费；不再次计算容量或查询可变资源。
pub(super) fn commit(
    frame: &mut SceneFrame<'_>,
    target: &mut crate::canvas_wgpu::WgpuCanvasTarget<'_>,
    uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    plan: AssetUpdatePlan,
) {
    let started = Instant::now();
    match plan {
        AssetUpdatePlan::Assets(plan) => {
            frame.renderer.update_assets(
                target.device,
                target.queue,
                target.encoder,
                uploads,
                frame.assets,
                *plan,
            );
            *frame.assets_dirty = false;
            *frame.scene_dirty = true;
        }
        AssetUpdatePlan::Residency(plan) => {
            frame.renderer.commit_material_texture_upload(
                target.device,
                target.queue,
                target.encoder,
                uploads,
                frame.assets,
                *plan,
            );
        }
    }
    *frame.texture_residency_dirty = false;
    frame.renderer.preparation_mut().asset_update_cpu_ns = elapsed_ns(started);
}
