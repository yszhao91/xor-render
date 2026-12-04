//! 原typed图生成：V1保留原节点和顺序，V2显式复用三层ARM采样。
use super::TerrainMaterialRecipe;
use crate::material_graph::*;
use xor_base::XorResult;

impl TerrainMaterialRecipe {
    /// 在原编译器验证地表规则与所有相位的采样成本后返回作者图。
    pub fn graph(&self) -> XorResult<MaterialGraph> {
        if self.micro_height.is_none() {
            self.graph_v1()
        } else {
            self.graph_v2()
        }
    }
    pub(super) fn finish_graph(&self, mut graph: MaterialGraph) -> XorResult<MaterialGraph> {
        graph.terrain_sampling = self.terrain_sampling;
        if let Some(v) = self.color_variation {
            let color = graph.outputs.base_color.expect("配方始终生成颜色节点");
            let next = graph.nodes.len() as u32;
            for (offset, operation) in [
                MaterialGraphOperation::Constant {
                    value: MaterialGraphValue::Vec2(v.scales_m),
                },
                MaterialGraphOperation::Constant {
                    value: MaterialGraphValue::Vec2(v.strengths),
                },
                MaterialGraphOperation::TerrainColorVariation {
                    color,
                    scales_m: next,
                    strengths: next + 1,
                },
            ]
            .into_iter()
            .enumerate()
            {
                graph.nodes.push(MaterialGraphNode {
                    id: next + offset as u32,
                    operation,
                });
            }
            graph.outputs.base_color = Some(next + 2);
        }
        compile_material_graph(&graph, MaterialGraphLimits::default())?;
        Ok(graph)
    }
    /// 生成原typed作者DAG；规则全部为原Inspector可编辑常量，保存/发布仍沿同图源。
    fn graph_v1(&self) -> XorResult<MaterialGraph> {
        self.validate()?;
        use MaterialGraphOperation as O;
        use MaterialGraphValue as V;
        let ops = [
            O::Constant {
                value: V::Vec2(self.slope),
            },
            O::Constant {
                value: V::Vec2(self.height),
            },
            O::Constant {
                value: V::Scalar(self.macro_scale),
            },
            O::Constant {
                value: V::Vec3(self.meters_per_tile),
            },
            O::TerrainWeights {
                slope: 0,
                height: 1,
                macro_scale: 2,
            },
            O::TerrainSample {
                slot: MaterialGraphTextureSlot::BaseColor,
                weights: 4,
                meters_per_tile: 3,
                gutter_fraction: self.gutter as f32 / (self.tile_size * 2) as f32,
            },
            O::TerrainSample {
                slot: MaterialGraphTextureSlot::Normal,
                weights: 4,
                meters_per_tile: 3,
                gutter_fraction: self.gutter as f32 / (self.tile_size * 2) as f32,
            },
            O::TerrainSample {
                slot: MaterialGraphTextureSlot::MetallicRoughness,
                weights: 4,
                meters_per_tile: 3,
                gutter_fraction: self.gutter as f32 / (self.tile_size * 2) as f32,
            },
            O::Swizzle {
                input: 7,
                components: vec![0],
            },
            O::Swizzle {
                input: 7,
                components: vec![1],
            },
            O::Swizzle {
                input: 7,
                components: vec![2],
            },
        ];
        let graph = MaterialGraph::new(
            ops.into_iter()
                .enumerate()
                .map(|(id, operation)| MaterialGraphNode {
                    id: id as u32,
                    operation,
                })
                .collect(),
            MaterialGraphSurfaceOutput {
                base_color: Some(5),
                normal_world: Some(6),
                occlusion: Some(8),
                roughness: Some(9),
                metallic: Some(10),
                ..Default::default()
            },
        );
        self.finish_graph(graph)
    }
}
