//! 单程序装配与原消费资格；不遍历目录、不生成程序selector分支。
use super::super::directory::error;
use super::{
    fields, graph, native, optics, sampling, terrain, ProgramConsumer, ProgramShaderPatch,
};
use crate::canvas_wgpu::CanvasRenderError;
use xor_asset::CompiledMaterialProgram;

pub(super) const MAX_SOURCE_BYTES: usize = 1_048_576;

/// 只借真实程序；生成时已按程序身份隔离，隐式导数不处于varying分派内。
pub(in crate::canvas_wgpu::scene) fn generate_one(
    program: &CompiledMaterialProgram,
    consumer: ProgramConsumer,
    available_texture_mask: u16,
) -> Result<ProgramShaderPatch, CanvasRenderError> {
    let mut declarations = fields::declarations();
    declarations.push_str(include_str!("common.wgsl"));
    declarations.push_str(&optics::source());
    declarations.push_str(&xor_asset::terrain_substrate_shader_library());
    declarations.push_str(include_str!("terrain.wgsl"));
    declarations.push_str(include_str!("height_blend.wgsl"));
    declarations.push_str(include_str!("../../terrain/surface_normals/sampling.wgsl"));
    let mut prelude = String::from(
        "let author_material = peek_material(input);\nlet terrain_frame=ag_terrain_frame(input.uv.xy,input.world_position,input.normal);\nlet terrain_material_position=terrain_frame.position;\nlet terrain_material_dx=dpdx(terrain_material_position);let terrain_material_dy=dpdy(terrain_material_position);\n",
    );
    let (emitted, native_bindings) = if let Some(module) = program.as_wgsl() {
        let native = native::emit(
            module,
            consumer,
            available_texture_mask,
            &mut declarations,
            &mut prelude,
        )?;
        (
            graph::Emitted {
                body: native.body,
                slots: module.reflection().texture_mask,
                terrain_slots: 0,
                arm_layers: 0,
                terrain_groups: 0,
            },
            Some((program.digest(), std::sync::Arc::new(native.bindings))),
        )
    } else {
        (
            graph::emit(
                program.as_graph().expect("已验证程序体"),
                consumer,
                available_texture_mask,
                &mut prelude,
            )?,
            None,
        )
    };
    if program.as_graph().is_some_and(|g| {
        g.instructions().iter().any(|node| {
            matches!(
                node.operation,
                xor_asset::MaterialGraphOperation::TerrainColorVariation { .. }
            )
        })
    }) {
        declarations.push_str(include_str!("terrain/color_variation.wgsl"));
    }
    let stochastic = program
        .as_graph()
        .is_some_and(|graph| graph.terrain_sampling().is_stochastic());
    if stochastic
        && (emitted.terrain_slots != 0 || emitted.arm_layers != 0 || emitted.terrain_groups != 0)
    {
        declarations.push_str(include_str!("terrain/stochastic.wgsl"));
    }
    for slot in 0..15 {
        if emitted.slots & (1 << slot) != 0 {
            declarations.push_str(&sampling::function(slot));
        }
        if emitted.terrain_slots & (1 << slot) != 0 {
            declarations.push_str(&terrain::function(slot, stochastic));
        }
    }
    for layer in 0..3 {
        if emitted.arm_layers & (1 << layer) != 0 {
            declarations.push_str(&terrain::arm_function(layer, stochastic));
        }
    }
    for mask in 1..16 {
        if emitted.terrain_groups & (1 << mask) != 0 {
            declarations.push_str(&super::terrain_group_shader::function(mask));
        }
    }
    let suffix = "var author_result=AuthorSurface();\n";
    let has_mask = super::mask::append(program, &mut declarations)?;
    let required = prelude
        .len()
        .checked_add(suffix.len())
        .and_then(|n| n.checked_add(emitted.body.len()))
        .ok_or_else(|| error("作者Shader源码长度溢出"))?;
    check_capacity(declarations.len(), required)?;
    prelude
        .try_reserve(suffix.len() + emitted.body.len())
        .map_err(|_| error("作者Shader源码无法分配"))?;
    prelude.push_str(suffix);
    prelude.push_str(&emitted.body);
    Ok(ProgramShaderPatch {
        declarations,
        prelude,
        has_mask,
        native: native_bindings,
    })
}

/// 保持原Surface资格；Main-only图不因全体作者拆批而申请无效AOV变体。
pub(in crate::canvas_wgpu::scene) fn program_affects_surface(
    program: &CompiledMaterialProgram,
) -> bool {
    program.as_wgsl().is_some()
        || program.as_graph().is_some_and(|g| {
            g.outputs().roughness.is_some()
                || g.outputs().normal_world.is_some()
                || super::super::super::terrain::surface_normals::requires_fine_normal(g)
        })
}

pub(super) fn check_capacity(a: usize, b: usize) -> Result<(), CanvasRenderError> {
    if a.checked_add(b).is_none_or(|n| n > MAX_SOURCE_BYTES) {
        return Err(error("作者程序联合WGSL超过首层有界源码容量"));
    }
    Ok(())
}
