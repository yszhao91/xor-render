use super::*;
use crate::material_graph::{
    compile_material_graph, MaterialGraphEdit, MaterialGraphLimits, MaterialGraphOverride,
    MaterialGraphValue,
};
fn recipe() -> TerrainMaterialRecipe {
    TerrainMaterialRecipe {
        version: 1,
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
        micro_height: None,
    }
}
#[test]
fn three_layer_recipe_preserves_sources_graph_budget_and_strict_rule_editing() {
    let r = recipe();
    let graph = r.graph().unwrap();
    let ir = compile_material_graph(&graph, MaterialGraphLimits::default()).unwrap();
    assert_eq!(ir.texture_mask(), 7);
    assert!(ir.outputs().normal_world.is_some());
    assert!(compile_material_graph(
        &graph,
        MaterialGraphLimits {
            max_samples: 26,
            ..Default::default()
        }
    )
    .is_err());
    let encoded = serde_json::to_vec(&r).unwrap();
    assert_eq!(
        serde_json::from_slice::<TerrainMaterialRecipe>(&encoded).unwrap(),
        r
    );
    let mut author = Some(MaterialGraphOverride::Graph(std::sync::Arc::new(graph)));
    let before = author.clone();
    assert!(MaterialGraphEdit::SetConstant {
        id: 3,
        value: MaterialGraphValue::Vec3([0., 1., 1.])
    }
    .apply_to(&mut author)
    .is_err());
    assert_eq!(author, before);
}
#[test]
fn atlas_wrap_gutters_keep_real_layer_pixels_and_normal_direction() {
    use image::{Rgba, RgbaImage};
    let r = recipe();
    let colors = [
        RgbaImage::from_pixel(2, 2, Rgba([10, 20, 30, 255])),
        RgbaImage::from_pixel(2, 2, Rgba([40, 50, 60, 255])),
        RgbaImage::from_pixel(2, 2, Rgba([70, 80, 90, 255])),
    ];
    let normal = RgbaImage::from_pixel(2, 2, Rgba([128, 128, 255, 255]));
    let arm = RgbaImage::from_pixel(2, 2, Rgba([255, 180, 0, 255]));
    let a =
        build_terrain_atlases(&r, std::array::from_fn(|i| [&colors[i], &normal, &arm])).unwrap();
    assert_eq!(a.base_color.dimensions(), (128, 128));
    for (x, y, color) in [(0, 0, 10), (127, 0, 40), (0, 127, 70), (127, 127, 70)] {
        assert_eq!(a.base_color.get_pixel(x, y)[0], color);
    }
    assert_eq!(*a.normal.get_pixel(0, 0), Rgba([128, 128, 255, 255]));
    let mut pixels = RgbaImage::new(56, 56);
    for y in 0..56 {
        for x in 0..56 {
            pixels.put_pixel(x, y, Rgba([x as u8, y as u8, 0, 255]));
        }
    }
    let a = build_terrain_atlases(&r, [[&pixels, &normal, &arm]; 3]).unwrap();
    assert_eq!(a.base_color.get_pixel(0, 0).0[..2], [52, 52]);
    assert_eq!(a.base_color.get_pixel(63, 63).0[..2], [3, 3]);
}
