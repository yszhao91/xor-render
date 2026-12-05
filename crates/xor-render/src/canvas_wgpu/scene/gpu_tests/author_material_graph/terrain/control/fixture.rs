//! 控制和参照共享真实高度Grid、相机、全部atlas；参照只替换原图权重，不读控制纹理。
use super::*;
use crate::{
    canvas_scene::{CanvasProjection, CanvasSceneCamera, CanvasTerrainBinding},
    production::{RenderTerrainControlAsset, RenderTerrainGridAsset, TerrainGridSettings},
};
pub(in crate::canvas_wgpu::scene::gpu_tests) fn input(
    control: Option<[u8; 4]>,
    expected: [f32; 3],
    mask: bool,
    gradient: bool,
) -> (
    CanvasSceneSnapshot,
    CanvasSceneSnapshot,
    RenderAssetSnapshot,
) {
    let source = Arc::new(
        xor_asset::HeightfieldPayload::from_heights(9, 9, vec![0.; 81].into(), Default::default())
            .unwrap(),
    );
    let settings = TerrainGridSettings {
        chunk_cells: 8,
        pixel_error: 0.5,
    };
    let (mesh, grid) = RenderTerrainGridAsset::from_heightfield(
        "terrain:control-actor".into(),
        1,
        source,
        [2., 1., 2.],
        settings,
        16 << 20,
    )
    .unwrap();
    let mut object = CanvasSceneObject::new("control-actor", CanvasSceneShape::Plane);
    object.mesh_asset = Some(mesh.key.clone());
    let m = &mut object.material;
    m.use_inline = true;
    m.inline_surface.alpha_mode = if mask {
        RenderAlphaMode::Mask
    } else {
        RenderAlphaMode::Opaque
    };
    m.inline_surface.alpha_cutoff = 0.5;
    m.inline_surface.base_color = [1.; 4];
    m.inline_surface.unlit = true;
    m.inline_surface.emissive_strength = 0.;
    m.inline_graph = Some(MaterialGraphOverride::Graph(Arc::new(automatic_graph())));
    m.inline_textures.base_color = Some("control-color".into());
    m.inline_textures.normal = Some("control-normal".into());
    m.inline_textures.metallic_roughness = Some("control-arm".into());
    let mut actual = CanvasSceneSnapshot {
        objects: vec![object],
        terrain_bindings: vec![CanvasTerrainBinding {
            object_id: "control-actor".into(),
            heightfield: None,
            control_map: control.map(|_| "control:source".into()),
            size: [2., 1., 2.],
            resolution: [9, 9],
            settings,
        }],
        camera: Some(CanvasSceneCamera {
            position: [0., 4., 0.],
            target: Some([0.; 3]),
            up: Some([0., 0., -1.]),
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.8,
                near: 0.1,
                far: 10.,
            },
            rotation_degrees: [0.; 3],
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
        }),
        ..Default::default()
    };
    actual.environment.mode = EnvironmentMode::Disabled;
    let mut reference = actual.clone();
    reference.terrain_bindings[0].control_map = None;
    let mut reference_graph = graph(0);
    reference_graph.nodes[0].operation = Op::Constant {
        value: Value::Vec3(expected),
    };
    if gradient {
        // 与2×2相同：两行左红右绿，全覆盖。原UV图独立证明端点双线性，未调用控制函数。
        reference_graph.nodes.extend([
            Node {
                id: 6,
                operation: Op::Uv { tex_coord: 0 },
            },
            Node {
                id: 7,
                operation: Op::Swizzle {
                    input: 6,
                    components: vec![0],
                },
            },
            Node {
                id: 8,
                operation: Op::Constant {
                    value: Value::Vec3([1., 0., 0.]),
                },
            },
            Node {
                id: 9,
                operation: Op::Constant {
                    value: Value::Vec3([0., 1., 0.]),
                },
            },
        ]);
        reference_graph.nodes[0].operation = Op::Mix {
            a: 8,
            b: 9,
            factor: 7,
        };
    }
    reference.objects[0].material.inline_graph =
        Some(MaterialGraphOverride::Graph(Arc::new(reference_graph)));
    let controls = control
        .map(|rgba| {
            let pixels = if gradient {
                vec![
                    255, 0, 0, 255, 0, 255, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255,
                ]
            } else {
                rgba.repeat(4)
            };
            RenderTerrainControlAsset::from_payload(
                "control:source".into(),
                1,
                Arc::new(
                    xor_asset::TerrainControlPayload::from_rgba(
                        2,
                        2,
                        pixels.into(),
                        Default::default(),
                    )
                    .unwrap(),
                ),
            )
            .unwrap()
        })
        .into_iter()
        .collect();
    let assets = RenderAssetSnapshot {
        meshes: vec![mesh],
        terrain_grids: vec![grid],
        terrain_controls: controls,
        textures: vec![
            atlas(
                "control-color",
                true,
                [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]],
            ),
            atlas(
                "control-normal",
                false,
                [
                    [128, 128, 255, 255],
                    [230, 128, 200, 255],
                    [128, 230, 200, 255],
                ],
            ),
            atlas(
                "control-arm",
                false,
                [[255, 51, 0, 255], [255, 128, 0, 255], [255, 204, 0, 255]],
            ),
        ],
        ..Default::default()
    };
    (actual, reference, assets)
}
fn automatic_graph() -> MaterialGraph {
    let mut result = graph(0);
    result.nodes.extend([
        Node {
            id: 6,
            operation: Op::Constant {
                value: Value::Vec2([0.9, 1.]),
            },
        },
        Node {
            id: 7,
            operation: Op::Constant {
                value: Value::Vec2([-10., -5.]),
            },
        },
        Node {
            id: 8,
            operation: Op::Constant {
                value: Value::Scalar(40.),
            },
        },
    ]);
    // y=0高于height区间，原自动规则真实rock=1；None和zero图均须保该原结果。
    result.nodes[0].operation = Op::TerrainWeights {
        slope: 6,
        height: 7,
        macro_scale: 8,
    };
    result
}
