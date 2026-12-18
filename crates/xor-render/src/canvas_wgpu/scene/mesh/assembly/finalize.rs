//! 原批次冷缓存与物理页打包；从builder纯拆分，数值/顺序保持。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
pub(super) fn finish(
    output: &mut SceneMesh,
    scene: &CanvasSceneSnapshot,
    assets: SceneMeshAssetView<'_>,
    stream_pages: bool,
) -> Result<(), CanvasRenderError> {
    output.reference_meshes =
        crate::canvas_wgpu::scene::reference_meshes::ReferenceMeshes::prepare_for_mesh(
            scene, &assets, output,
        )?;
    output.transparent = super::super::transparent::directory(output);
    output.glass = super::super::transparent::glass_directory(output);
    output.glass_demand =
        crate::canvas_wgpu::scene::pipeline::glass::GlassDemand::from_batches(&output.batches);
    output.has_authored_lines = output.batches.iter().any(|b| {
        b.primitive.is_authored_line()
            && b.draw_domain != super::super::SceneDrawDomain::VisualFeedback
    });
    output.has_opaque_surfaces = output.batches.iter().any(|batch| {
        batch.draw_domain != super::super::SceneDrawDomain::VisualFeedback
            && !batch.indices.is_empty()
            && batch.material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend
    });
    output.has_coated_surfaces = output
        .batches
        .iter()
        .any(|b| b.material_key.coated() && !b.material_key.specular_textured());
    output.has_coated_blend = output.batches.iter().any(|b| {
        b.material_key.coated()
            && !b.material_key.specular_textured()
            && b.material.surface.alpha_mode == crate::production::RenderAlphaMode::Blend
    });
    for batch in &output.batches {
        if !batch.material_key.specular_textured() {
            continue;
        }
        let blend = batch.material.surface.alpha_mode == crate::production::RenderAlphaMode::Blend;
        if batch.material_key.coated() {
            output.specular_demand.coated = true;
            output.specular_demand.coated_blend |= blend;
        } else {
            output.specular_demand.base = true;
            output.specular_demand.base_blend |= blend;
        }
    }
    output.has_always_shaded = output.batches.iter().any(|batch| batch.always_shaded);
    output.main_layer_demands = [
        crate::canvas_wgpu::scene::pipeline::MainLayerDemand::cold(
            output,
            crate::canvas::RenderCanvasProfile::Scene3D,
        ),
        crate::canvas_wgpu::scene::pipeline::MainLayerDemand::cold(
            output,
            crate::canvas::RenderCanvasProfile::Game,
        ),
    ];
    let page_limit = if let Some(limit) = assets.joint_cpu_limit {
        let logical = crate::canvas_wgpu::scene::cpu_preparation::mesh_capacity_bytes(output);
        limit
            .checked_sub(logical)
            .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "SceneCPU逻辑/物理联合容量",
                required_bytes: logical,
                max_bytes: limit,
            })?
    } else {
        assets.geometry_prepare_limit_bytes
    };
    super::super::paging::pack_with_limit_cancellable(
        output,
        assets.geometry_page_bytes.min(assets.max_buffer_size),
        page_limit,
        assets.cancel,
        stream_pages,
    )?;
    output.material_graph_mask_sources =
        crate::canvas_wgpu::scene::material_graph_plan::mask_sources(&output.batches);
    Ok(())
}
