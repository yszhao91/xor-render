//! 三个ARM向量采样共享给权重和PBR输出，避免二次读取同一图集。
use super::super::TerrainMaterialRecipe;
use crate::material_graph::*;
use xor_base::XorResult;

impl TerrainMaterialRecipe {
    pub(in crate::material_graph::terrain) fn graph_v2(&self) -> XorResult<MaterialGraph> {
        self.validate()?;
        let micro = self.micro_height.as_ref().expect("V2已验证明确来源");
        use MaterialGraphOperation as O;
        use MaterialGraphValue as V;
        let gutter = self.gutter as f32 / (self.tile_size * 2) as f32;
        let arm_samples = [7, 8, 9];
        let mut ops = vec![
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
            O::Constant {
                value: V::Scalar(micro.strength),
            },
            O::Constant {
                value: V::Scalar(micro.transition),
            },
        ];
        for layer in 0..3 {
            ops.push(O::TerrainArmSample {
                layer,
                meters_per_tile: 3,
                gutter_fraction: gutter,
            });
        }
        ops.extend([
            O::TerrainHeightWeights {
                weights: 4,
                arm_samples,
                strength: 5,
                transition: 6,
            },
            O::TerrainSample {
                slot: MaterialGraphTextureSlot::BaseColor,
                weights: 10,
                meters_per_tile: 3,
                gutter_fraction: gutter,
            },
            O::TerrainSample {
                slot: MaterialGraphTextureSlot::Normal,
                weights: 10,
                meters_per_tile: 3,
                gutter_fraction: gutter,
            },
            O::TerrainArmBlend {
                weights: 10,
                arm_samples,
            },
            O::Swizzle {
                input: 13,
                components: vec![0],
            },
            O::Swizzle {
                input: 13,
                components: vec![1],
            },
            O::Swizzle {
                input: 13,
                components: vec![2],
            },
        ]);
        let graph = MaterialGraph::new(
            ops.into_iter()
                .enumerate()
                .map(|(id, operation)| MaterialGraphNode {
                    id: id as u32,
                    operation,
                })
                .collect(),
            MaterialGraphSurfaceOutput {
                base_color: Some(11),
                normal_world: Some(12),
                occlusion: Some(14),
                roughness: Some(15),
                metallic: Some(16),
                ..Default::default()
            },
        );
        self.finish_graph(graph)
    }
}
