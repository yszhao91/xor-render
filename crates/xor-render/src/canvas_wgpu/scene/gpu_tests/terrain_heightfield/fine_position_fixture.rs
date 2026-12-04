//! 固定正交XZ与同唯一高度源，材质分别证明海拔分层和三平面坐标。
use super::*;
use crate::production::{RenderTextureAsset, RenderTextureMip};
use xor_asset::{
    MaterialGraph, MaterialGraphNode as Node, MaterialGraphOperation as Op, MaterialGraphOverride,
    MaterialGraphSurfaceOutput as Output, MaterialGraphTextureSlot as Slot,
    MaterialGraphValue as Value,
};
pub(super) fn input(pattern: bool) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = fine_normals::input();
    let (mesh, pair) = RenderTerrainGridAsset::from_heightfield(
        assets.meshes[0].key.clone(),
        2,
        assets.terrain_grids[0].source().clone(),
        [16., 10., 8.],
        scene.terrain_bindings[0].settings,
        16 << 20,
    )
    .unwrap();
    scene.terrain_bindings[0].size = pair.size();
    // 主图隔离材质数据，保留lit资格；旧细法线合同另保真实方向光照。
    scene.lights[0].intensity = 0.;
    assets.meshes[0] = mesh;
    assets.terrain_grids[0] = pair;
    assets.textures = vec![
        atlas("fine-color", true, pattern),
        atlas("fine-arm", false, pattern),
    ];
    let m = &mut scene.objects[0].material;
    m.inline_surface.base_color = [1.; 4];
    m.inline_textures.base_color = Some("fine-color".into());
    m.inline_textures.metallic_roughness = Some("fine-arm".into());
    let c = |id, value| Node {
        id,
        operation: Op::Constant { value },
    };
    let mut nodes = vec![
        c(0, Value::Vec2([0.95, 1.])),
        c(1, Value::Vec2([-0.1, 0.1])),
        c(2, Value::Scalar(40.)),
        c(3, Value::Vec3([2., 3., 4.])),
        Node {
            id: 4,
            operation: Op::TerrainWeights {
                slope: 0,
                height: 1,
                macro_scale: 2,
            },
        },
    ];
    if pattern {
        nodes[4] = c(4, Value::Vec3([1., 0., 0.]));
    }
    for (id, slot) in [(5, Slot::BaseColor), (6, Slot::MetallicRoughness)] {
        nodes.push(Node {
            id,
            operation: Op::TerrainSample {
                slot,
                weights: 4,
                meters_per_tile: 3,
                gutter_fraction: 0.03125,
            },
        });
    }
    nodes.push(Node {
        id: 7,
        operation: Op::Swizzle {
            input: 6,
            components: vec![1],
        },
    });
    m.inline_graph = Some(MaterialGraphOverride::Graph(Arc::new(MaterialGraph::new(
        nodes,
        Output {
            base_color: Some(5),
            emissive: Some(5),
            roughness: Some(7),
            ..Default::default()
        },
    ))));
    (scene, assets)
}
fn atlas(key: &str, srgb: bool, pattern: bool) -> RenderTextureAsset {
    let mut mips = Vec::new();
    for level in 0..8 {
        let size = 128 >> level;
        let mut pixels = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let layer = (usize::from(x >= size / 2) + 2 * usize::from(y >= size / 2)).min(2);
                let value = if pattern {
                    if (x + y) % 2 == 0 {
                        [240, 220, 20, 255]
                    } else {
                        [20, 40, 240, 255]
                    }
                } else if srgb {
                    [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]][layer]
                } else {
                    [[255, 51, 0, 255], [255, 128, 0, 255], [255, 204, 0, 255]][layer]
                };
                pixels.extend_from_slice(&value);
            }
        }
        mips.push(RenderTextureMip {
            width: size,
            height: size,
            rgba8: pixels.into(),
        });
    }
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb,
        mips,
        mip_provenance: None,
        cooked_bc7: None,
    }
}
