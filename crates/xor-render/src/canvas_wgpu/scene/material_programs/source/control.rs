//! Control只借单程序生成器，保原TerrainWeights规则与联合lookup准入。
use super::super::directory::error;
use super::{expression, generate_one, ProgramConsumer, ProgramShaderPatch};
use crate::canvas_wgpu::CanvasRenderError;
use xor_asset::{CompiledMaterialProgram, MaterialGraphOperation as Op};

pub(in crate::canvas_wgpu::scene) fn generate_controlled_one(
    program: &CompiledMaterialProgram,
    consumer: ProgramConsumer,
    available_texture_mask: u16,
) -> Result<ProgramShaderPatch, CanvasRenderError> {
    let mut patch = generate_one(program, consumer, available_texture_mask)?;
    let Some(graph) = program.as_graph() else {
        return Err(error("Control绑定只接已证明TerrainWeights语义的图程序"));
    };
    let prefix = "ag1_n";
    let mut controlled = false;
    for (node, instruction) in graph.instructions().iter().enumerate() {
        if !matches!(instruction.operation, Op::TerrainWeights { .. }) {
            continue;
        }
        let expression = expression::expression(graph, node, prefix, "author_material")?;
        let original = format!("let {prefix}{node}={expression};");
        if !patch.prelude.contains(&original) {
            continue;
        }
        let replacement =
            format!("let {prefix}{node}=ag_control_weights({expression},terrain_control_value);");
        patch.replace_generated(&original, &replacement);
        controlled = true;
    }
    if controlled && !graph.accepts_extra_texture_samples(4) {
        return Err(error("控制图四次读取与作者材质的联合采样超出预算"));
    }
    if !controlled {
        return if matches!(consumer, ProgramConsumer::Main) {
            Err(error(
                "Control绑定必须沿实际可达TerrainWeights图，不接受无效声明",
            ))
        } else {
            Ok(patch)
        };
    }
    patch
        .declarations
        .push_str(include_str!("terrain_control.wgsl"));
    patch.prepend_generated("let terrain_control_value=ag_terrain_control(input.uv.xy);\n");
    super::generate::check_capacity(patch.declarations.len(), patch.prelude.len())?;
    Ok(patch)
}
