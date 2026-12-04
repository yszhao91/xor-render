//! 两个相离dyadic矩形，各槽grid2/grid1覆盖同一闭表面；没有跨槽距离匹配。
use super::*;
use crate::production::{RenderAlphaMode, RenderMaterialAsset, RenderMaterialSurface};

#[derive(Clone, Copy)]
pub(super) struct Case {
    pub label: &'static str,
    pub unlit: bool,
    pub masked: bool,
    pub mirrored: bool,
    pub backside: bool,
}

pub(super) const CASES: [Case; 4] = [
    Case {
        label: "lit-unlit-front",
        unlit: true,
        masked: false,
        mirrored: false,
        backside: false,
    },
    Case {
        label: "lit-unlit-mirror",
        unlit: true,
        masked: false,
        mirrored: true,
        backside: false,
    },
    Case {
        label: "opaque-mask-front",
        unlit: false,
        masked: true,
        mirrored: false,
        backside: false,
    },
    Case {
        label: "opaque-mask-rear-two-sided",
        unlit: false,
        masked: true,
        mirrored: false,
        backside: true,
    },
];

pub(super) const RECTS: [[f32; 4]; 2] = [[-0.75, -0.125, -0.5, 0.5], [0.125, 0.75, -0.5, 0.5]];

fn mesh(key: &str, cells: [u32; 2], reverse_slot0: bool) -> RenderMeshAsset {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut submeshes = Vec::new();
    for (slot, count) in cells.into_iter().enumerate() {
        let [left, right, bottom, top] = RECTS[slot];
        let first_vertex = vertices.len() as u32;
        let first_index = indices.len() as u32;
        for y in 0..=count {
            for x in 0..=count {
                let u = x as f32 / count as f32;
                let v = y as f32 / count as f32;
                vertices.push(RenderMeshVertex {
                    position: [left + (right - left) * u, bottom + (top - bottom) * v, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    uv: [u, v],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                });
            }
        }
        for y in 0..count {
            for x in 0..count {
                let a = first_vertex + y * (count + 1) + x;
                let triangles = [[a, a + 1, a + count + 2], [a, a + count + 2, a + count + 1]];
                if slot == 0 && reverse_slot0 {
                    indices.extend(triangles[1]);
                    indices.extend(triangles[0]);
                } else {
                    indices.extend(triangles.into_iter().flatten());
                }
            }
        }
        submeshes.push(RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: first_index,
            index_count: indices.len() as u32 - first_index,
            material_slot: slot as u32,
            default_material: Some(
                if slot == 0 {
                    "boundary-red"
                } else {
                    "boundary-green"
                }
                .into(),
            ),
        });
    }
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision: 1,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes,
    }
}

fn material(key: &str, color: [f32; 3], case: Case, second: bool) -> RenderMaterialAsset {
    let surface = RenderMaterialSurface {
        base_color: [color[0], color[1], color[2], 1.0],
        emissive_color: color,
        emissive_strength: 1.0,
        unlit: second && case.unlit,
        double_sided: case.backside,
        alpha_mode: if second && case.masked {
            RenderAlphaMode::Mask
        } else {
            RenderAlphaMode::Opaque
        },
        ..Default::default()
    };
    RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: key.into(),
        revision: 1,
        label: key.into(),
        surface,
        textures: Default::default(),
    }
}

pub(super) fn assets(case: Case, tie: bool) -> RenderAssetSnapshot {
    let mut levels = vec![RenderMeshLodLevel {
        mesh_key: "boundary-coarse".into(),
        revision: 1,
        geometric_error_local: 0.0,
    }];
    if tie {
        levels.push(RenderMeshLodLevel {
            mesh_key: "boundary-tie".into(),
            revision: 1,
            geometric_error_local: 0.0,
        });
    }
    RenderAssetSnapshot {
        meshes: vec![
            mesh("boundary-fine", [2, 2], false),
            mesh("boundary-coarse", [1, 1], false),
            mesh("boundary-tie", [1, 1], true),
            mesh("boundary-manual", [1, 2], tie),
        ],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "boundary-fine".into(),
            base_revision: 1,
            revision: 1,
            levels,
        }],
        materials: vec![
            material("boundary-red", [1.0, 0.0, 0.0], case, false),
            material("boundary-green", [0.0, 1.0, 0.0], case, true),
        ],
        ..Default::default()
    }
}

pub(super) fn scene(case: Case, manual: bool) -> CanvasSceneSnapshot {
    let mut scene = fixture::scene();
    let mut object = CanvasSceneObject::new("boundary-whole", CanvasSceneShape::Plane);
    object.mesh_asset = Some(
        if manual {
            "boundary-manual"
        } else {
            "boundary-fine"
        }
        .into(),
    );
    object.cast_shadows = false;
    if case.mirrored {
        object.scale = [-1.25, 0.75, 2.0];
    }
    if case.backside {
        object.rotation_degrees = [0.0, 180.0, 0.0];
    }
    scene.objects = vec![object];
    scene
}

pub(super) fn reference(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    case: Case,
    assets: &RenderAssetSnapshot,
    requests: &[RenderCanvasRequest],
    style: CanvasDisplayStyle,
) -> frame::Capture {
    let config = ProductionRendererConfig {
        gpu_mesh_lod: false,
        ..fixture::config()
    };
    let mut renderer = fixture::renderer(device, &scene(case, true), assets, config);
    renderer.set_display_style(style);
    capture::draw(&mut renderer, device, queue, requests)
}
