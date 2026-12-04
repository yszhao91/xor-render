//! 独立f64插值方程与实际生产GPU方向对照，覆盖弯曲基/镜像/双面/未贴图。
use super::*;
use crate::canvas_scene::{CanvasProjection, CanvasSceneCamera};
use crate::production::{
    RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, RenderSubmesh, RenderTextureAsset,
    RenderTextureMip,
};

const POSITION: [[f64; 3]; 3] = [[-0.75, -0.75, 0.0], [0.75, -0.75, 0.0], [0.0, 0.75, 0.0]];
const NORMAL: [[f64; 3]; 3] = [[0.0, 0.0, 1.0], [0.6, 0.0, 0.8], [0.0, 0.6, 0.8]];
const TANGENT: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.8, 0.0, -0.6], [1.0, 0.0, 0.0]];

pub(super) fn fixture(
    scale: [f32; 3],
    back: bool,
    mapped: bool,
    sign: f32,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    object.mesh_asset = Some("curved".into());
    object.scale = scale;
    object.cast_shadows = false;
    object.material.inline_surface.double_sided = back;
    object.material.inline_surface.roughness = 0.5;
    if mapped {
        object.material.inline_textures.normal = Some("normal".into());
    }
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        camera: Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
            position: [0.0, 0.0, 3.0],
            rotation_degrees: [0.0; 3],
            target: Some([0.0; 3]),
            up: None,
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.0,
                near: 0.1,
                far: 10.0,
            },
        }),
        ..Default::default()
    };
    let assets = RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            uv1: None,
            key: "curved".into(),
            revision: 1,
            vertices: (0..3)
                .map(|i| RenderMeshVertex {
                    position: POSITION[i].map(|v| v as f32),
                    normal: NORMAL[i].map(|v| v as f32),
                    tangent: [
                        TANGENT[i][0] as f32,
                        TANGENT[i][1] as f32,
                        TANGENT[i][2] as f32,
                        sign,
                    ],
                    uv: [0.5; 2],
                })
                .collect::<Vec<_>>()
                .into(),
            indices: if back { vec![0, 2, 1] } else { vec![0, 1, 2] }.into(),
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: 3,
                material_slot: 0,
                default_material: None,
            }],
        }],
        textures: vec![RenderTextureAsset {
            cooked_bc7: None,
            mip_provenance: None,
            key: "normal".into(),
            revision: 1,
            srgb: false,
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: vec![210, 160, 235, 255].into(),
            }],
        }],
        ..Default::default()
    };
    (scene, assets)
}

pub(super) fn unit(v: [f64; 3]) -> [f64; 3] {
    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| x / length)
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn weights(x: f64, y: f64, scale: [f32; 3]) -> [f64; 3] {
    let x = x / f64::from(scale[0]);
    let y = y / f64::from(scale[1]);
    let c = (y + 0.75) / 1.5;
    let b = (1.0 - c + x / 0.75) * 0.5;
    [1.0 - b - c, b, c]
}

#[test]
#[ignore = "真实GPU：32F表面方向逐像素对照独立Mikk插值，属性/Storage镜像非均匀和双面"]
fn production_tbn_float_values_match_independent_interpolation_equation() {
    for storage in [true, false] {
        let (device, queue) = device_with_limits(
            false,
            (!storage).then(|| wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }),
        );
        let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
        for scale in [[1.0; 3], [-1.25, 0.75, 0.5], [-1.25, -0.75, 0.5]] {
            for back in [false, true] {
                for mapped in [false, true] {
                    for sign in [-1.0, 1.0] {
                        let (scene, assets) = fixture(scale, back, mapped, sign);
                        renderer.set_assets(&assets);
                        renderer.set_scene(&scene);
                        render_frame(&mut renderer, &device, &queue);
                        let pixels =
                            super::tangent_probe_support::normals(&renderer, &device, &queue);
                        let name = format!(
                            "tbn-storage{storage}-scale{scale:?}-back{back}-mapped{mapped}-sign{sign}"
                        );
                        let raw = pixels
                            .iter()
                            .flatten()
                            .flat_map(|v| v.to_le_bytes())
                            .collect::<Vec<_>>();
                        super::image::save(&name, "rgba32f", &raw);
                        let parity = if scale.into_iter().filter(|v| *v < 0.0).count() % 2 == 1 {
                            -1.0
                        } else {
                            1.0
                        };
                        let n = NORMAL
                            .map(|v| unit(std::array::from_fn(|i| v[i] / f64::from(scale[i]))));
                        let t = TANGENT
                            .map(|v| unit(std::array::from_fn(|i| v[i] * f64::from(scale[i]))));
                        let b: [[f64; 3]; 3] = std::array::from_fn(|i| {
                            unit(cross(n[i], t[i])).map(|v| v * f64::from(sign) * parity)
                        });
                        let mut tested = 0;
                        let mut worst = 0.0_f64;
                        for (index, actual) in pixels.iter().enumerate() {
                            if actual[3] < 0.5 {
                                continue;
                            }
                            let w = weights(
                                (index % 64) as f64 / 32.0 + 1.0 / 64.0 - 1.0,
                                1.0 - (index / 64) as f64 / 32.0 - 1.0 / 64.0,
                                scale,
                            );
                            if w.iter().any(|v| *v < 0.02) {
                                continue;
                            }
                            let interpolate = |basis: [[f64; 3]; 3]| -> [f64; 3] {
                                std::array::from_fn(|axis| {
                                    (0..3).map(|i| w[i] * basis[i][axis]).sum()
                                })
                            };
                            let ni = interpolate(n).map(|v| if back { -v } else { v });
                            let expected = if mapped {
                                let ti = interpolate(t);
                                let bi = interpolate(b);
                                let sample = [210.0, 160.0, 235.0].map(|v| v / 255.0 * 2.0 - 1.0);
                                unit(std::array::from_fn(|i| {
                                    ti[i] * sample[0] + bi[i] * sample[1] + ni[i] * sample[2]
                                }))
                            } else {
                                unit(ni)
                            };
                            for axis in 0..3 {
                                worst = worst.max((f64::from(actual[axis]) - expected[axis]).abs());
                            }
                            tested += 1;
                        }
                        assert!(tested > 400, "需要真实三角覆盖而非空背景: {scale:?} {back}");
                        assert!(
                            worst < 0.000003,
                            "storage={storage} scale={scale:?} back={back} mapped={mapped} sign={sign} error={worst}"
                        );
                        eprintln!(
                            "TBN storage={storage} scale={scale:?} back={back} mapped={mapped} sign={sign} samples={tested} max={worst}"
                        );
                    }
                }
            }
        }
    }
}
