//! 重用实际材质、位置与法线函数；共享输出不再次实现PBR或UV算法。
use super::super::ScenePipelines;
use crate::{canvas::CanvasAuxiliaryOutputs, production::SpecularAaMode};

pub(super) fn source(
    pipelines: &ScenePipelines,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
) -> String {
    source_for_quality_layout(
        pipelines.storage_instances,
        pipelines.environment_flavor
            != super::super::environment::EnvironmentPipelineFlavor::LegacyModes,
        pipelines.shadow_cascades,
        outputs,
        temporal_aa,
        pipelines.material_quality,
    )
}

/// location14只属于实际动态Motion族；Attributes身份流明确迁到15。
pub(super) fn source_dynamic(
    pipelines: &ScenePipelines,
    outputs: CanvasAuxiliaryOutputs,
    taa: bool,
    dynamic: bool,
) -> String {
    let mut source = source(pipelines, outputs, taa);
    if !dynamic {
        return source;
    }
    assert!(outputs.motion_vectors);
    source = source.replace(
        "@location(14) source_id: u32,",
        "@location(15) source_id: u32,",
    );
    source=source.replace("@builtin(instance_index) instance_slot: u32,","@location(14) previous_position: vec4<f32>,\n    @builtin(instance_index) instance_slot: u32,");
    source=source.replace("    let previous_position = scene_position(previous.model, input.position, motion_view.previous_view_projection);", "    if input.previous_position.w != 1.0 { return result; }\n    let previous_position = scene_position(previous.model, input.previous_position.xyz, motion_view.previous_view_projection);");
    source
}

pub(super) fn source_dynamic_author(
    p: &ScenePipelines,
    o: CanvasAuxiliaryOutputs,
    taa: bool,
    dynamic: bool,
    a: Option<&super::author::SurfaceAuthorDescriptor>,
) -> Result<
    super::super::material_programs::ProgramShaderSource,
    crate::canvas_wgpu::CanvasRenderError,
> {
    use super::super::material_programs::ProgramShaderSource;
    match a {
        None => Ok(ProgramShaderSource::trusted(source_dynamic(
            p, o, taa, dynamic,
        ))),
        Some(a) => a
            .source
            .as_ref()
            .map(|s| s.as_ref().clone())
            .ok_or_else(
                || crate::canvas_wgpu::CanvasRenderError::ProgramPreparationFailed {
                    stage: "author surface source",
                    reason: "实际AOV变体缺少可信source计划".into(),
                },
            ),
    }
}

#[cfg(test)]
pub(super) fn source_for_temporal_layout(
    storage: bool,
    full_environment: bool,
    cascades: bool,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
) -> String {
    source_for_statistics_layout(
        storage,
        full_environment,
        cascades,
        outputs,
        temporal_aa,
        false,
    )
}

/// Surface与实际主程序共用统计材质族；作者输出mask不产生另一套材质选择。
#[cfg(test)]
pub(super) fn source_for_statistics_layout(
    storage: bool,
    full_environment: bool,
    cascades: bool,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
    statistics: bool,
) -> String {
    source_for_quality_layout(
        storage,
        full_environment,
        cascades,
        outputs,
        temporal_aa,
        if statistics {
            SpecularAaMode::GeometricAndTexture
        } else {
            SpecularAaMode::Disabled
        },
    )
}

/// 实际主程序选择的同一族，足迹不增加group1统计面。
pub(in crate::canvas_wgpu::scene) fn source_for_quality_layout(
    storage: bool,
    full_environment: bool,
    cascades: bool,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
    quality: SpecularAaMode,
) -> String {
    let with_frame = matches!(
        quality,
        SpecularAaMode::GeometricAndTexture | SpecularAaMode::TextureFootprint
    );
    let mut source = super::super::pipeline::shader_source_with_material_quality(
        storage,
        full_environment,
        cascades,
        quality,
    );
    if outputs.object_id && !storage {
        source = source.replace(
            "@builtin(instance_index) instance_slot: u32,",
            "@location(14) source_id: u32,\n    @builtin(instance_index) instance_slot: u32,",
        );
    }
    if outputs.motion_vectors {
        source.push_str(include_str!("motion_input.wgsl"));
        source.push_str(if storage {
            "\nfn motion_identity_matches(draw: u32, previous: vec4<u32>) -> bool { if draw >= arrayLength(&draw_object_refs) { return false; } let reference = draw_object_refs[draw]; if reference.x >= arrayLength(&object_metadata) { return false; } return previous.w == 1u && all(reference.xyz == previous.xyz) && object_meta_valid(object_metadata[reference.x], reference); }\n"
        } else {
            "\nfn motion_identity_matches(draw: u32, previous: vec4<u32>) -> bool { return motion_view.reserved.y == 0u; }\n"
        });
        source.push_str(include_str!("motion_vertex.wgsl"));
    } else {
        source.push_str(include_str!("surface_vertex.wgsl"));
    }
    source.push_str(if outputs.object_id && storage {
        "\n@group(2) @binding(9) var<storage, read> surface_ids: array<u32>;\nfn source_token(input: SceneInput, draw: u32) -> u32 { if draw >= arrayLength(&surface_ids) { return 0u; } return surface_ids[draw]; }\n"
    } else if outputs.object_id {
        "\nfn source_token(input: SceneInput, draw: u32) -> u32 { return input.source_id; }\n"
    } else {
        "\nfn source_token(input: SceneInput, draw: u32) -> u32 { return 0u; }\n"
    });
    // 沿原主VS直接读取builtin标量的兼容策略；避免命名builtin后再次传递。
    // 本轮非零first_instance丢ID与Naga/DX12补偿相关仍须新产物真实GPU确证。
    source.push_str("\n@vertex fn vs_surface(input: SceneInput) -> ScreenSurfaceOutput { return surface_vertex(input, input.instance_slot, source_token(input, input.instance_slot)); }\n");
    if storage {
        source.push_str("\n@vertex fn vs_surface_visible(input: SceneInput) -> ScreenSurfaceOutput { let length = arrayLength(&visible_draw_refs); if input.instance_slot >= length || visible_base.x >= length - input.instance_slot { return invalid_surface_vertex(); } let draw = visible_draw_refs[visible_base.x + input.instance_slot]; return surface_vertex(input, draw, source_token(input, draw)); }\n");
    }
    let mut fields = String::new();
    let mut writes = String::new();
    if outputs.normal_roughness {
        fields.push_str("@location(0) normal_roughness: vec4<f32>,\n");
        writes.push_str("result.normal_roughness = vec4<f32>(normal, roughness);\n");
    }
    if outputs.object_id {
        fields.push_str("@location(1) object_id: vec2<u32>,\n");
        writes.push_str(
            "result.object_id = vec2<u32>(vertex.source_id & 65535u, vertex.source_id >> 16u);\n",
        );
    }
    if outputs.motion_vectors {
        fields.push_str("@location(2) motion_vectors: vec4<f32>,\n");
        writes.push_str("result.motion_vectors = motion_value(vertex.current_clip, vertex.previous_clip, vertex.motion_valid);\n");
    }
    if temporal_aa {
        source.push_str(include_str!("predicted_depth.wgsl"));
        fields.push_str("@location(3) predicted_previous_depth: f32,\n");
        writes.push_str("result.predicted_previous_depth = predicted_previous_depth(vertex.previous_clip, vertex.motion_valid);\n");
    }
    let result = if fields.is_empty() {
        String::new()
    } else {
        format!("struct SurfaceValues {{ {fields} }}\n")
    };
    source.push_str(&result);
    source.push_str(
        "@fragment fn fs_surface(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool)",
    );
    if !fields.is_empty() {
        source.push_str(" -> SurfaceValues");
    }
    source.push_str(" {\n");
    source.push_str(if with_frame {
        include_str!("surface_fragment_statistics.wgsl")
    } else {
        include_str!("surface_fragment.wgsl")
    });
    if !fields.is_empty() {
        source.push_str("var result: SurfaceValues;\n");
        source.push_str(&writes);
        source.push_str("return result;\n");
    }
    source.push_str("}\n");
    if !outputs.normal_roughness && !outputs.motion_vectors && !temporal_aa {
        source.push_str("\n@fragment fn fs_native_surface(vertex: ScreenSurfaceOutput)");
        if !fields.is_empty() {
            source.push_str(" -> SurfaceValues");
        }
        source.push_str(" { if !material_slot_valid(vertex.material_slot) { discard; }\n");
        if !fields.is_empty() {
            source.push_str("var result: SurfaceValues;\n");
            source.push_str(&writes);
            source.push_str("return result;\n");
        }
        source.push_str("}\n");
    }
    source
}

#[cfg(test)]
pub(super) fn source_for_layout(
    storage: bool,
    full_environment: bool,
    cascades: bool,
    outputs: CanvasAuxiliaryOutputs,
) -> String {
    source_for_temporal_layout(storage, full_environment, cascades, outputs, false)
}

#[cfg(test)]
#[path = "normal_sampling_tests.rs"]
mod normal_sampling_tests;
