//! 冷摘要目录与额度寿命、单程序实际Main/Surface完整Naga源。
use super::*;
use std::sync::Arc;
use xor_asset::{
    MaterialGraph, MaterialGraphNode as Node, MaterialGraphOperation as Op,
    MaterialGraphSurfaceOutput as Output, MaterialGraphTextureSlot as Slot,
    MaterialGraphValue as Value,
};
mod capacity;
mod control;
mod eligibility;
mod host_export;
mod native;
mod optics;
pub(super) mod shaders;
mod terrain;
mod xsl;

fn compiled(nodes: Vec<Node>, outputs: Output) -> Arc<xor_asset::CompiledMaterialProgram> {
    xor_asset::CompiledMaterialProgram::from_graph(
        xor_asset::shared_material_graph_program(Arc::new(MaterialGraph::new(nodes, outputs)))
            .unwrap(),
    )
}
fn constant(value: f32) -> Arc<xor_asset::CompiledMaterialProgram> {
    compiled(
        vec![Node {
            id: 41,
            operation: Op::Constant {
                value: Value::Scalar(value),
            },
        }],
        Output {
            roughness: Some(41),
            ..Default::default()
        },
    )
}
fn sampled(slot: Slot) -> Arc<xor_asset::CompiledMaterialProgram> {
    compiled(
        vec![
            Node {
                id: 10,
                operation: Op::Uv { tex_coord: 0 },
            },
            Node {
                id: 20,
                operation: Op::Sample { slot, uv: Some(10) },
            },
            Node {
                id: 30,
                operation: Op::Swizzle {
                    input: 20,
                    components: vec![0, 1, 2],
                },
            },
            Node {
                id: 40,
                operation: Op::Constant {
                    value: Value::Scalar(0.25),
                },
            },
        ],
        Output {
            base_color: Some(30),
            roughness: Some(40),
            ..Default::default()
        },
    )
}
