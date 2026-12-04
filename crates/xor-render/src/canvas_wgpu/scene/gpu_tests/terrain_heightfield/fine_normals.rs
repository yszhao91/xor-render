//! 真粗LOD与fine参照共同消费派生法线；旧票据保留旧矩阵，不能拿CPU结果冒充GPU。
use super::*;
use xor_asset::{
    MaterialGraph, MaterialGraphNode as Node, MaterialGraphOperation as Op, MaterialGraphOverride,
    MaterialGraphSurfaceOutput as Output, MaterialGraphValue as Value,
};

pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = fixture::input();
    let heights = (0..33 * 9)
        .map(|i| 0.08 * ((i % 33) as f32 * 0.65).sin() * ((i / 33) as f32 * 0.7).cos())
        .collect::<Arc<[f32]>>();
    let source = Arc::new(
        xor_asset::HeightfieldPayload::from_heights(33, 9, heights, Default::default()).unwrap(),
    );
    let settings = TerrainGridSettings {
        chunk_cells: 8,
        pixel_error: 64.,
    };
    let (mesh, pair) = RenderTerrainGridAsset::from_heightfield(
        assets.meshes[0].key.clone(),
        1,
        source,
        [16., 2., 8.],
        settings,
        16 << 20,
    )
    .unwrap();
    assets.meshes[0] = mesh;
    assets.terrain_grids[0] = pair;
    scene.terrain_bindings[0].settings = settings;
    let actor = &mut scene.objects[0];
    actor.material.inline_surface.emissive_strength = 0.;
    // 不连接normal_world，公开Normal AOV也必须从fine base取得，不能回退粗三角插值。
    actor.material.inline_graph = Some(MaterialGraphOverride::Graph(Arc::new(MaterialGraph::new(
        vec![
            Node {
                id: 0,
                operation: Op::Constant {
                    value: Value::Vec2([0., 0.03]),
                },
            },
            Node {
                id: 1,
                operation: Op::Constant {
                    value: Value::Vec2([100., 200.]),
                },
            },
            Node {
                id: 2,
                operation: Op::Constant {
                    value: Value::Scalar(40.),
                },
            },
            Node {
                id: 3,
                operation: Op::TerrainWeights {
                    slope: 0,
                    height: 1,
                    macro_scale: 2,
                },
            },
        ],
        Output {
            base_color: Some(3),
            ..Default::default()
        },
    ))));
    // 原LOD资格只接静态lit地形；方向光使主图也真实消费细法线，不使用unlit假参照。
    let mut sun = crate::canvas_scene::CanvasSceneLight::new(
        "fine-normal-sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    sun.direction = [-0.3, -1., -0.2];
    scene.lights.push(sun);
    (scene, assets)
}

pub(super) fn equal_shading(a: &capture::Capture, b: &capture::Capture) {
    let mut covered = 0;
    let mut variation = std::collections::HashSet::new();
    // 两视口同一正交XZ，几何高度允许不同；只对真实共同覆盖比较Main与Normal附件。
    for i in 0..64 * 32 {
        if a.depth(i) <= 0. || b.depth(i) <= 0. {
            continue;
        }
        covered += 1;
        for axis in 0..3 {
            let offset = i * 8 + axis * 2;
            let half = |v: &capture::Capture| {
                half::f16::from_bits(u16::from_le_bytes(
                    v.raw[1][offset..offset + 2].try_into().unwrap(),
                ))
                .to_f32()
            };
            assert!(
                (half(a) - half(b)).abs() <= 0.002,
                "LOD不能改变fine法线，除附件半精度量化误差：pixel=({},{}) axis={axis} coarse={} fine={}",
                i % 64,
                i / 64,
                half(a),
                half(b)
            );
            assert!(
                a.rgba[i * 4 + axis].abs_diff(b.rgba[i * 4 + axis]) <= 1,
                "坡度权重主图不能沿粗三角改变，允许最终UNORM一档量化：pixel=({},{}) axis={axis} coarse={} fine={}",
                i % 64,
                i / 64,
                a.rgba[i * 4 + axis],
                b.rgba[i * 4 + axis]
            );
        }
        variation.insert(u16::from_le_bytes(
            a.raw[1][i * 8..i * 8 + 2].try_into().unwrap(),
        ));
    }
    assert!(covered > 200);
    assert!(
        variation.len() > 8,
        "必须实际覆盖非平面fine法线，不能用flat假阳性"
    );
}

#[test]
#[ignore = "真实GPU：矩形heightfield粗LOD主图/Normal一致，矩阵Delta与旧帧租约"]
fn terrain_fine_normals_actual_lod_main_aov_and_held_transform_delta() {
    let context = super::super::shared_surface::fixture::context(false);
    let (scene, assets) = input();
    let views = fixture::views();
    let mut actual = f::renderer(&context, &scene, &assets, fixture::config(true), false);
    let mut exact = f::renderer(&context, &scene, &assets, fixture::config(false), false);
    let a = capture::submit(
        capture::encode(&mut actual, &context, &views).unwrap(),
        &context,
        "terrain-fine-normal-coarse",
    );
    let reference = capture::submit(
        capture::encode(&mut exact, &context, &views).unwrap(),
        &context,
        "terrain-fine-normal-reference",
    );
    observation::levels(&actual, &context, "terrain-fine-normal-levels", [3; 4]);
    equal_shading(&a, &reference);
    let old = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_terrain_normal_owner();
    let held = capture::encode(&mut actual, &context, &views).unwrap();
    let mut moved = scene.clone();
    moved.objects[0].rotation_degrees[1] = 7.;
    moved.objects[0].scale[1] = 1.75;
    assert!(actual.set_scene(&moved));
    let updated = capture::encode(&mut actual, &context, &views).unwrap();
    let new = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_terrain_normal_owner();
    assert!(Arc::ptr_eq(&old.texture, &new.texture));
    assert!(!old.lease.same_allocation(&new.lease));
    assert!(!actual.diagnostics().scene_mesh_rebuilt);
    assert_eq!(
        actual
            .diagnostics()
            .texture_residency
            .uploaded_sampling_uniform_bytes,
        144
    );
    let retained = capture::submit(held, &context, "terrain-fine-normal-held-old");
    equal_shading(&retained, &reference);
    let changed = capture::submit(updated, &context, "terrain-fine-normal-held-new");
    exact.set_scene(&moved);
    let changed_reference = capture::submit(
        capture::encode(&mut exact, &context, &views).unwrap(),
        &context,
        "terrain-fine-normal-moved-reference",
    );
    equal_shading(&changed, &changed_reference);
}
