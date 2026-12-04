//! 真GPU证明ARM.a影响Main/Normal/Roughness，零权重高层不得被微高度复活。
use super::*;
fn height_graph(base: [f32; 3], strength: f32) -> MaterialGraph {
    let mut result = graph(0);
    result.nodes[0].operation = Op::Constant {
        value: Value::Vec3(base),
    };
    for id in [2, 3] {
        if let Op::TerrainSample { weights, .. } = &mut result.nodes[id].operation {
            *weights = 11;
        }
    }
    result.nodes[4].operation = Op::TerrainArmBlend {
        weights: 11,
        arm_samples: [6, 7, 8],
    };
    for layer in 0..3 {
        result.nodes.push(Node {
            id: 6 + layer,
            operation: Op::TerrainArmSample {
                layer: layer as u8,
                meters_per_tile: 1,
                gutter_fraction: 0.03125,
            },
        });
    }
    result.nodes.push(Node {
        id: 9,
        operation: Op::Constant {
            value: Value::Scalar(strength),
        },
    });
    result.nodes.push(Node {
        id: 10,
        operation: Op::Constant {
            value: Value::Scalar(0.01),
        },
    });
    result.nodes.push(Node {
        id: 11,
        operation: Op::TerrainHeightWeights {
            weights: 0,
            arm_samples: [6, 7, 8],
            strength: 9,
            transition: 10,
        },
    });
    result
}
#[test]
#[ignore = "真实GPU：共享ARM微高度权重、零层排除与强度0及Main/AOV同行"]
fn terrain_arm_height_reuse_actual_main_normal_roughness() {
    let context = base::context(false);
    let (mut scene, mut assets) = base::scene_assets();
    scene.objects.truncate(1);
    scene.lights.clear();
    scene.environment.mode = EnvironmentMode::Disabled;
    let normals = [[128., 128., 255.], [230., 128., 200.], [128., 230., 200.]];
    for (index, (weights, strength, heights, expected)) in [
        ([0.5, 0.5, 0.], 1., [0, 255, 255], [0., 1., 0.]),
        ([0.5, 0.5, 0.], 1., [255, 0, 255], [1., 0., 0.]),
        ([0.5, 0.5, 0.], 0., [0, 255, 255], [0.5, 0.5, 0.]),
        ([0., 0., 0.], 1., [0, 255, 255], [1., 0., 0.]),
    ]
    .into_iter()
    .enumerate()
    {
        assets.textures = vec![
            atlas(
                "height-color",
                true,
                [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]],
            ),
            atlas(
                "height-normal",
                false,
                [
                    [128, 128, 255, 255],
                    [230, 128, 200, 255],
                    [128, 230, 200, 255],
                ],
            ),
            atlas(
                "height-arm",
                false,
                [
                    [255, 51, 0, heights[0]],
                    [255, 204, 0, heights[1]],
                    [255, 128, 0, heights[2]],
                ],
            ),
        ];
        let m = &mut scene.objects[0].material;
        m.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Opaque;
        m.inline_surface.base_color = [1.; 4];
        m.inline_surface.unlit = true;
        m.inline_surface.emissive_strength = 0.;
        m.inline_graph = Some(MaterialGraphOverride::Graph(Arc::new(height_graph(
            weights, strength,
        ))));
        m.inline_textures.base_color = Some("height-color".into());
        m.inline_textures.normal = Some("height-normal".into());
        m.inline_textures.metallic_roughness = Some("height-arm".into());
        let mut renderer =
            fixture::renderer(&context, 0, SceneMsaaMode::Disabled, 64, &scene, &assets);
        let observed = fixture::draw(
            &mut renderer,
            &context,
            &scene,
            &format!("terrain-height-blend-{index}"),
        );
        let pixel = 16 * 64 + 32;
        assert_ne!(observed.id(pixel), 0);
        let rgba = &observed.rgba[pixel * 4..pixel * 4 + 4];
        for axis in 0..3 {
            if expected[axis] == 0. {
                assert!(rgba[axis] < 10, "零权重层被复活: {rgba:?}");
            } else {
                assert!(rgba[axis] > 80, "微高度层未进入实际Main: {rgba:?}");
            }
        }
        let value: Vec<f64> = observed.raw[1][pixel * 8..pixel * 8 + 8]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| half::f16::from_bits(u16::from_le_bytes([b[0], b[1]])).to_f64())
            .collect();
        let mut normal = [0.; 3];
        for layer in 0..3 {
            let n = normals[layer].map(|v| v / 127.5 - 1.);
            let length = n.iter().map(|v| v * v).sum::<f64>().sqrt();
            for axis in 0..3 {
                normal[axis] += n[axis] / length * expected[layer];
            }
        }
        let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
        for axis in 0..3 {
            assert!(
                (value[axis] - normal[axis] / length).abs() < 0.004,
                "真实微高度法线AOV不一致: {value:?}"
            );
        }
        let roughness = 0.2 * expected[0] + 0.8 * expected[1] + 128. / 255. * expected[2];
        assert!(
            (value[3] - roughness).abs() < 0.002,
            "共享ARM粗糙度AOV不一致: {value:?}"
        );
    }
}
