//! CAD原显示中性DTO；不在L1依赖CAD或重做三角化。
use super::super::fixture::Input;
use super::*;
use crate::production::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh};
use sha2::{Digest, Sha256};
#[derive(serde::Deserialize)]
pub(super) struct Slot {
    index_start: u32,
    index_count: u32,
    side_mask: Option<u8>,
    edge_indices: Vec<u32>,
}
#[derive(serde::Deserialize)]
pub(super) struct Data {
    #[serde(flatten)]
    pub(super) base: Input,
    submeshes: Vec<Slot>,
}
pub(super) fn load() -> (Data, String) {
    let bytes =
        std::fs::read(std::env::var_os("XOR_CONTOUR_FIXTURE").expect("须先导出实际CAD v2 fixture"))
            .unwrap();
    let sha = format!("{:x}", Sha256::digest(&bytes));
    assert_eq!(
        sha,
        std::env::var("XOR_CONTOUR_FIXTURE_SHA256").expect("须绑定导出原件SHA")
    );
    let data: Data = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(data.base.schema, "xor.coplanar-contour/v2");
    assert_eq!(
        data.base.source_sha256,
        "329542cc74b8c27e15274a3acbd257c52a782b682d2ad697e41600f973819e11"
    );
    assert_eq!(
        data.base.camera_sha256,
        "fc6e1936a660105825c6d3604fc0e6aba7d9a3480ec2568c8c80a5add5cb163a"
    );
    assert!(data.base.surface_only && !data.base.indices.is_empty());
    assert!(data.submeshes.iter().any(|s| s.side_mask.is_some()));
    (data, sha)
}
impl Data {
    pub(super) fn asset(&self) -> RenderMeshAsset {
        let asset = RenderMeshAsset {
            key: self.base.mesh_key.clone(),
            revision: 1,
            vertices: self
                .base
                .vertices
                .iter()
                .map(|v| RenderMeshVertex {
                    position: v.position,
                    normal: v.normal,
                    uv: v.uv,
                    tangent: v.tangent,
                })
                .collect::<Vec<_>>()
                .into(),
            indices: self.base.indices.clone().into(),
            uv1: None,
            animation: None,
            submeshes: self
                .submeshes
                .iter()
                .map(|s| RenderSubmesh {
                    primitive: s
                        .side_mask
                        .map_or(RenderPrimitiveBinding::Surface, |side_mask| {
                            RenderPrimitiveBinding::SurfaceContours { side_mask }
                        }),
                    index_start: s.index_start,
                    index_count: s.index_count,
                    edge_indices: Some(s.edge_indices.clone().into()),
                    material_slot: 0,
                    default_material: None,
                    uv1_available: false,
                    tangent_tex_coord: 0,
                    volume_transform: None,
                })
                .collect(),
        };
        asset.validate().unwrap();
        asset
    }
}
pub(super) fn assert_capture(capture: &probe::Capture) {
    assert_eq!(capture.hdr.len(), 64 * 64 * 8);
    assert_eq!(capture.depth.len(), 64 * 64 * 4);
    assert!(
        capture
            .hdr
            .as_chunks::<2>()
            .0
            .iter()
            .all(|b| u16::from_le_bytes(*b) & 0x7c00 != 0x7c00)
    );
    assert!(
        capture
            .depth
            .as_chunks::<4>()
            .0
            .iter()
            .all(|b| f32::from_le_bytes(*b).is_finite())
    );
}
pub(super) fn color(capture: &probe::Capture, pixel: usize) -> &[u8] {
    &capture.hdr[pixel * 8..pixel * 8 + 8]
}

fn triangles(
    key: &str,
    points: &[[f32; 2]],
    triangles: &[[usize; 3]],
    true_edges: &[[usize; 2]],
    contours: bool,
) -> RenderMeshAsset {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut submeshes = Vec::new();
    for triangle in triangles {
        let start = indices.len() as u32;
        let mut mask = 0;
        let mut edges = Vec::new();
        for opposite in 0..3 {
            let a = triangle[(opposite + 1) % 3];
            let b = triangle[(opposite + 2) % 3];
            if true_edges
                .iter()
                .any(|edge| *edge == [a, b] || *edge == [b, a])
            {
                mask |= 1 << opposite;
                edges.extend([
                    start + (opposite as u32 + 1) % 3,
                    start + (opposite as u32 + 2) % 3,
                ]);
            }
        }
        for &at in triangle {
            let [x, y] = points[at];
            vertices.push(RenderMeshVertex {
                position: [x, y, 0.],
                normal: [0., 0., 1.],
                uv: [(x + 1.) * 0.5, (y + 1.) * 0.5],
                tangent: [1., 0., 0., 1.],
            });
            indices.push(indices.len() as u32);
        }
        submeshes.push(RenderSubmesh {
            primitive: if contours && mask != 0 {
                RenderPrimitiveBinding::SurfaceContours { side_mask: mask }
            } else {
                RenderPrimitiveBinding::Surface
            },
            index_start: start,
            index_count: 3,
            edge_indices: Some(edges.into()),
            material_slot: 0,
            default_material: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
        });
    }
    let asset = RenderMeshAsset {
        key: key.into(),
        revision: 1,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes,
        uv1: None,
        animation: None,
    };
    asset.validate().unwrap();
    asset
}

pub(super) fn annulus_scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let annulus = triangles(
        "contour-annulus",
        &[
            [-1., -1.],
            [1., -1.],
            [1., 1.],
            [-1., 1.],
            [-0.35, -0.35],
            [0.35, -0.35],
            [0.35, 0.35],
            [-0.35, 0.35],
        ],
        &[
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ],
        &[
            [0, 1],
            [1, 2],
            [2, 3],
            [3, 0],
            [4, 5],
            [5, 6],
            [6, 7],
            [7, 4],
        ],
        true,
    );
    let back = triangles(
        "contour-back",
        &[[-0.8, -0.8], [0.8, -0.8], [0.8, 0.8], [-0.8, 0.8]],
        &[[0, 1, 2], [0, 2, 3]],
        &[[0, 1], [1, 2], [2, 3], [3, 0]],
        true,
    );
    let front = triangles(
        "contour-front",
        &[[-0.12, -1.1], [0.12, -1.1], [0.12, 1.1], [-0.12, 1.1]],
        &[[0, 1, 2], [0, 2, 3]],
        &[],
        false,
    );
    let mut scene = CanvasSceneSnapshot {
        camera: Some(crate::canvas_scene::CanvasSceneCamera {
            position: [0., 0., 3.],
            target: Some([0.; 3]),
            up: Some([0., 1., 0.]),
            rotation_degrees: [0.; 3],
            projection: crate::canvas_scene::CanvasProjection::Orthographic {
                vertical_size: 2.8,
                near: 0.1,
                far: 10.,
            },
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
        }),
        ..Default::default()
    };
    for (id, mesh, z, color) in [
        ("contour-original", &annulus, 0., [0.66, 0.72, 0.85, 1.]),
        ("contour-behind", &back, -0.5, [0.3, 0.55, 0.7, 1.]),
        ("contour-occluder", &front, 0.3, [0.8, 0.3, 0.15, 1.]),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
        object.mesh_asset = Some(mesh.key.clone());
        object.position[2] = z;
        object.cast_shadows = false;
        object.material.inline_surface.unlit = true;
        object.material.inline_surface.double_sided = true;
        object.material.inline_surface.base_color = color;
        object.material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
        scene.objects.push(object);
    }
    (
        scene,
        RenderAssetSnapshot {
            meshes: vec![annulus, back, front],
            ..Default::default()
        },
    )
}
