//! 全部原生产目录与新增Temporal票据共同装配；执行仍由唯一原Scene编码器承担。
use crate::production::frame_graph as fg;
use crate::{AccessMode, PassId, RenderGraph, ResourceType};
use fg::assembly::add_pass;
use fg::{resources, EnvironmentGraphState, ProductionPass, ProductionRendererConfig};

#[allow(clippy::too_many_arguments)]
pub(in crate::production::frame_graph) fn build_with_scene_post_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&fg::EnvironmentBatchGraphPlan>,
    occlusion: fg::OcclusionGraphState,
    mesh_lod: fg::MeshLodGraphState,
    geometry_pages: &[fg::GeometryGraphPage],
    shadow_families: &[fg::ShadowGraphFamily],
    materials: &fg::MaterialGraphLayout,
    casters: &fg::ShadowCasterGraphLayout,
    csm: &fg::ShadowCsmGraphLayout,
    count: &fg::DrawCountGraphLayout,
    auxiliary: &fg::AuxiliaryGraphLayout,
    temporal: &fg::TemporalGraphLayout,
    color: &fg::TemporalColorGraphLayout,
    sources: Option<fg::TemporalColorGraphSources>,
    light_directory: &fg::LocalLightDirectoryGraphLayout,
    scene_post: &fg::ScenePostGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    let config = config.sanitized();
    let mut graph = RenderGraph::new();
    let shadows = fg::shadows::import(&mut graph, shadow_families, config.shadows_enabled());
    let mut attachments = resources::attachments_with_temporal(
        &mut graph,
        config.bloom.enabled,
        config.scene_msaa,
        shadows,
        sources,
    );
    let mut mapped = Vec::new();
    let csm_inputs = fg::shadow_csm::import(&mut graph, csm);
    let temporal_inputs = fg::temporal::access::import(&mut graph, temporal);
    let color_inputs = fg::temporal::color::access::import(&mut graph, color, sources);
    let geometry_inputs = fg::geometry::import(&mut graph, geometry_pages);
    let material_inputs = fg::materials::import(&mut graph, materials);
    if !material_inputs.uploads.is_empty() {
        // Copy由同一FrameUploads在执行图前录入；这里只声明真实根Write，不复制第二次。
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::SceneUpload,
            Vec::new(),
            material_inputs.uploads.clone(),
        );
    }
    let lights = fg::light_directory::access::import(&mut graph, light_directory);
    let visible = resources::resource(
        &mut graph,
        "visible_instance_ids",
        ResourceType::Buffer,
        true,
    );
    let count_inputs = fg::draw_count::import(&mut graph, count);
    let indirect = count_inputs.source_args.unwrap_or_else(|| {
        resources::resource(
            &mut graph,
            "indexed_indirect_arguments",
            ResourceType::Buffer,
            true,
        )
    });
    let lod_draw_bases = if mesh_lod == fg::MeshLodGraphState::Render {
        Some(fg::lod::attach(&mut graph, &mut mapped, visible, indirect))
    } else {
        None
    };
    if lod_draw_bases.is_none() && config.gpu_visibility {
        let mut inputs = [
            "world_object_bounds",
            "draw_object_refs",
            "object_identity_meta",
            "draw_bin_catalog",
        ]
        .map(|name| {
            (
                resources::resource(&mut graph, name, ResourceType::Buffer, false),
                AccessMode::Read,
            )
        })
        .to_vec();
        if config.gpu_spatial_visibility {
            inputs.push((
                resources::resource(
                    &mut graph,
                    "spatial_nodes_and_permutation",
                    ResourceType::Buffer,
                    false,
                ),
                AccessMode::Read,
            ));
        }
        let scratch = resources::resource(
            &mut graph,
            "visibility_prefix_and_counters",
            ResourceType::Buffer,
            true,
        );
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::GpuVisibility,
            inputs,
            vec![
                (visible, AccessMode::Write),
                (indirect, AccessMode::Write),
                (scratch, AccessMode::Write),
            ],
        );
    }
    if config.gpu_local_lights {
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::LocalLightTiles,
            lights.tiles_inputs.clone(),
            lights.tiles_outputs.clone(),
        );
    }
    if config.gpu_local_lights {
        fg::light_directory::access::attach(&mut graph, &mut mapped, &lights);
    }
    if config.shadows_enabled() {
        let mut shadow_inputs = geometry_inputs.clone();
        shadow_inputs.extend_from_slice(&csm_inputs.raster);
        shadow_inputs.extend_from_slice(&material_inputs.shadow_mask);
        shadow_inputs.extend(fg::shadow_casters::attach(&mut graph, &mut mapped, casters));
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::ShadowMap,
            shadow_inputs,
            attachments
                .shadows
                .iter()
                .map(|id| (*id, AccessMode::Write))
                .collect(),
        );
    }
    if let fg::OcclusionGraphState::Render {
        seed_nonempty,
        view_count,
    } = occlusion
    {
        fg::occlusion::attach(
            &mut graph,
            &mut mapped,
            seed_nonempty,
            view_count,
            &geometry_inputs,
        );
    }
    fg::draw_count::attach(&mut graph, &mut mapped, &count_inputs);
    let mut hdr_inputs = if let Some(batch) = batch {
        fg::bounded::attach(&mut graph, &mut mapped, batch)
    } else {
        fg::environment::attach(&mut graph, &mut mapped, environment)
    };
    hdr_inputs.extend_from_slice(&csm_inputs.lighting);
    let surface_lighting = auxiliary.split_light.map(|_| hdr_inputs.clone());
    hdr_inputs.extend_from_slice(&count_inputs.raster);
    hdr_inputs.extend_from_slice(&geometry_inputs);
    hdr_inputs.extend_from_slice(&material_inputs.hdr);
    hdr_inputs.extend(attachments.shadows.iter().map(|id| (*id, AccessMode::Read)));
    if config.gpu_visibility {
        hdr_inputs.extend([(visible, AccessMode::Read), (indirect, AccessMode::Read)]);
    }
    if let Some(bases) = lod_draw_bases {
        hdr_inputs.push((bases, AccessMode::Read));
    }
    if config.gpu_local_lights {
        hdr_inputs.extend_from_slice(&lights.hdr);
    }
    // 明确临时写、HDR采样、再由时序全覆盖的物理顺序。
    if color.clouds {
        let scratch = color_inputs.candidate[0];
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::CloudTrace,
            vec![],
            vec![(scratch, AccessMode::Write)],
        );
        hdr_inputs.push((scratch, AccessMode::Read));
    }
    add_pass(
        &mut graph,
        &mut mapped,
        ProductionPass::HdrForward,
        hdr_inputs,
        fg::msaa::hdr_outputs(&attachments),
    );
    if auxiliary.enabled() {
        // 复用已导入的真实目录与producer输出，避免另一套选择状态或独立Scene权威。
        let mut inputs = geometry_inputs.clone();
        // 提前着色与前向读同一环境、CSM、阴影、光表和云层暂存。SSAO 仍在其后。
        if let Some(mut lighting) = surface_lighting {
            lighting.extend(attachments.shadows.iter().map(|id| (*id, AccessMode::Read)));
            if config.gpu_local_lights {
                lighting.extend_from_slice(&lights.hdr);
            }
            if color.clouds {
                lighting.push((color_inputs.candidate[0], AccessMode::Read));
            }
            inputs.extend(lighting);
        }
        inputs.extend_from_slice(&temporal_inputs.raster);
        if temporal.enabled() && temporal.storage() {
            // motion VS读取当前真实Select行；不因已有indirect依赖而漏记这个Buffer。
            if let Some(selected) = graph
                .resources()
                .find(|resource| resource.name == "mesh_lod_selected_levels")
                .map(|resource| resource.id)
            {
                inputs.push((selected, AccessMode::Read));
            }
        }
        inputs.extend_from_slice(&material_inputs.hdr);
        inputs.extend_from_slice(&count_inputs.raster);
        if config.gpu_visibility {
            inputs.extend([(visible, AccessMode::Read), (indirect, AccessMode::Read)]);
        }
        if let Some(bases) = lod_draw_bases {
            inputs.push((bases, AccessMode::Read));
        }
        fg::auxiliary::attach(&mut graph, &mut mapped, auxiliary, inputs);
    }
    let mut reactive_inputs = geometry_inputs.clone();
    reactive_inputs.extend_from_slice(&material_inputs.hdr);
    reactive_inputs.extend_from_slice(&count_inputs.raster);
    if config.gpu_visibility {
        reactive_inputs.extend([(visible, AccessMode::Read), (indirect, AccessMode::Read)]);
    }
    if let Some(bases) = lod_draw_bases {
        reactive_inputs.push((bases, AccessMode::Read));
    }
    for name in [
        "surface_scene_instance_transforms",
        "surface_scene_instance_appearances",
        "surface_draw_object_refs",
        "surface_object_metadata",
        "surface_material_parameters",
        "surface_view_uniforms",
    ] {
        if let Some(id) = graph.resources().find(|r| r.name == name).map(|r| r.id) {
            reactive_inputs.push((id, AccessMode::Read));
        }
    }
    if let Some(color) = fg::temporal::color::access::attach_resolve(
        &mut graph,
        &mut mapped,
        auxiliary,
        &color_inputs,
        &attachments,
        reactive_inputs,
        config.temporal_aa == crate::production::TemporalAaMode::TaaSsil,
    ) {
        attachments.hdr = color;
    }
    let color_capture = fg::temporal::color::access::capture(&graph, auxiliary, &color_inputs);
    attachments.hdr = fg::scene_post::attach(
        &mut graph,
        &mut mapped,
        scene_post,
        auxiliary,
        attachments.hdr,
    );
    if config.bloom.enabled {
        for (pass, input, output) in [
            (
                ProductionPass::BloomExtract,
                attachments.hdr,
                attachments.bloom_a,
            ),
            (
                ProductionPass::BloomBlurHorizontal,
                attachments.bloom_a,
                attachments.bloom_b,
            ),
            (
                ProductionPass::BloomBlurVertical,
                attachments.bloom_b,
                attachments.bloom_a,
            ),
        ] {
            add_pass(
                &mut graph,
                &mut mapped,
                pass,
                vec![(input, AccessMode::Read)],
                vec![(output, AccessMode::Write)],
            );
        }
    }
    fg::post::attach(&mut graph, &mut mapped, attachments, config.spatial_aa);
    fg::temporal::access::attach_capture(
        &mut graph,
        &mut mapped,
        temporal,
        &temporal_inputs,
        color_capture,
    );
    (graph, mapped)
}
