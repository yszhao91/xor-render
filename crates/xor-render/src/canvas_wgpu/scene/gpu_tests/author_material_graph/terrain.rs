//! 真主图和法线/粗糙度附件验证三层独立PBR，远距必须停在独立页尾而非1×1混色。
pub(in crate::canvas_wgpu::scene::gpu_tests) mod control;
mod height_blend;
use super::*;
use crate::production::{RenderTextureAsset, RenderTextureMip};
use xor_asset::MaterialGraphTextureSlot as Slot;
fn atlas(key: &str, srgb: bool, values: [[u8; 4]; 3]) -> RenderTextureAsset {
    let mut mips = Vec::new();
    for level in 0..8 {
        let size = 128 >> level;
        let mut pixels = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let tile = (usize::from(x >= size / 2) + 2 * usize::from(y >= size / 2)).min(2);
                pixels.extend_from_slice(if size == 1 {
                    &[85, 85, 170, 255]
                } else {
                    &values[tile]
                });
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
fn graph(layer: usize) -> MaterialGraph {
    let mut weights = [0.; 3];
    weights[layer] = 1.;
    let nodes = vec![
        Node {
            id: 0,
            operation: Op::Constant {
                value: Value::Vec3(weights),
            },
        },
        Node {
            id: 1,
            operation: Op::Constant {
                value: Value::Vec3([2., 3., 4.]),
            },
        },
        Node {
            id: 2,
            operation: Op::TerrainSample {
                slot: Slot::BaseColor,
                weights: 0,
                meters_per_tile: 1,
                gutter_fraction: 0.03125,
            },
        },
        Node {
            id: 3,
            operation: Op::TerrainSample {
                slot: Slot::Normal,
                weights: 0,
                meters_per_tile: 1,
                gutter_fraction: 0.03125,
            },
        },
        Node {
            id: 4,
            operation: Op::TerrainSample {
                slot: Slot::MetallicRoughness,
                weights: 0,
                meters_per_tile: 1,
                gutter_fraction: 0.03125,
            },
        },
        Node {
            id: 5,
            operation: Op::Swizzle {
                input: 4,
                components: vec![1],
            },
        },
    ];
    MaterialGraph::new(
        nodes,
        Output {
            base_color: Some(2),
            normal_world: Some(3),
            roughness: Some(5),
            ..Default::default()
        },
    )
}
#[test]
#[ignore = "真实GPU：三层atlas近远色彩、法线与粗糙度以及1×1串色拒绝"]
fn terrain_atlas_actual_pbr_near_far_and_layer_safe_mips() {
    let context = base::context(false);
    let (mut scene, mut assets) = base::scene_assets();
    scene.objects.truncate(1);
    scene.lights.clear();
    scene.environment.mode = EnvironmentMode::Disabled;
    assets.textures = vec![
        atlas(
            "terrain-color",
            true,
            [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]],
        ),
        atlas(
            "terrain-normal",
            false,
            [
                [128, 128, 255, 255],
                [230, 128, 200, 255],
                [128, 230, 200, 255],
            ],
        ),
        atlas(
            "terrain-arm",
            false,
            [[255, 51, 0, 255], [255, 128, 0, 255], [255, 204, 0, 255]],
        ),
    ];
    let normals = [[128., 128., 255.], [230., 128., 200.], [128., 230., 200.]];
    for far in [false, true] {
        for layer in 0..3 {
            let m = &mut scene.objects[0].material;
            m.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Opaque;
            m.inline_surface.base_color = [1.; 4];
            m.inline_surface.unlit = true;
            m.inline_surface.emissive_strength = 0.;
            m.inline_graph = Some(MaterialGraphOverride::Graph(Arc::new(graph(layer))));
            m.inline_textures.base_color = Some("terrain-color".into());
            m.inline_textures.normal = Some("terrain-normal".into());
            m.inline_textures.metallic_roughness = Some("terrain-arm".into());
            let scale = if far { 1024. } else { 1. };
            scene.objects[0].scale = [scale, scale, 1.];
            if let Some(camera) = &mut scene.camera {
                camera.projection = crate::canvas_scene::CanvasProjection::Orthographic {
                    vertical_size: 2.8 * scale,
                    near: 0.1,
                    far: 10.,
                };
            }
            let mut renderer =
                fixture::renderer(&context, 0, SceneMsaaMode::Disabled, 64, &scene, &assets);
            let observed = fixture::draw(
                &mut renderer,
                &context,
                &scene,
                &format!("terrain-atlas-layer{layer}-far{far}"),
            );
            let pixel = 16 * 64 + 32;
            assert_ne!(observed.id(pixel), 0);
            let rgba = &observed.rgba[pixel * 4..pixel * 4 + 4];
            assert!(rgba[layer] > 100, "真实颜色未采到独立层: {rgba:?}");
            for other in 0..3 {
                if other != layer {
                    assert!(rgba[other] < 10, "远距atlas串层: {rgba:?}");
                }
            }
            let value: Vec<f64> = observed.raw[1][pixel * 8..pixel * 8 + 8]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| half::f16::from_bits(u16::from_le_bytes([b[0], b[1]])).to_f64())
                .collect();
            let n = normals[layer].map(|v| v / 127.5 - 1.);
            let length = n.iter().map(|v| v * v).sum::<f64>().sqrt();
            for axis in 0..3 {
                assert!(
                    (value[axis] - n[axis] / length).abs() < 0.004,
                    "主图/AOV地表法线错误: {value:?}"
                );
            }
            assert!(
                (value[3] - [0.2, 128. / 255., 0.8][layer]).abs() < 0.002,
                "PBR层粗糙度错误: {value:?}"
            );
        }
    }
}
