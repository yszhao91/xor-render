//! 作者源、精度和原PBR通道合同；不以CPU图编译冒称GPU画质已验收。
mod assets;
mod budget;
mod png_output;
mod recipe;

use super::super::{TerrainMaterialLayer, TerrainMaterialMicroHeight, TerrainMaterialRecipe};
fn recipe(version: u32) -> TerrainMaterialRecipe {
    TerrainMaterialRecipe {
        version,
        layers: std::array::from_fn(|i| TerrainMaterialLayer {
            name: format!("layer{i}"),
            base_color: "asset:0000000000000001".into(),
            normal: "asset:0000000000000002".into(),
            arm: "asset:0000000000000003".into(),
        }),
        terrain_sampling: Default::default(),
        color_variation: None,
        tile_size: 64,
        gutter: 4,
        meters_per_tile: [2., 3., 4.],
        slope: [0.2, 0.6],
        height: [20., 100.],
        macro_scale: 40.,
        micro_height: (version == 2).then(|| TerrainMaterialMicroHeight {
            sources: std::array::from_fn(|i| format!("asset:{:016x}", i + 4)),
            strength: 0.5,
            transition: 0.1,
        }),
    }
}
