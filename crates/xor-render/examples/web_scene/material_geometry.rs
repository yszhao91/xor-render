//! 只将现有MeshBuilder的高细分球投影为原资产，所有对照共享同一Arc。
use std::sync::OnceLock;
use xor_render::{
    MeshBuilder,
    production::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh},
};

pub(super) fn sphere() -> RenderMeshAsset {
    static MESH: OnceLock<RenderMeshAsset> = OnceLock::new();
    MESH.get_or_init(|| {
        let (vertices, indices) = MeshBuilder::sphere(1.0, 96, 64);
        let count = indices.len() as u32;
        RenderMeshAsset {
            key: "material-board-sphere".into(),
            revision: 1,
            vertices: vertices
                .into_iter()
                .map(|v| RenderMeshVertex {
                    position: v.position,
                    normal: v.normal,
                    uv: v.uv,
                    tangent: v.tangent,
                })
                .collect::<Vec<_>>()
                .into(),
            indices: indices.into(),
            uv1: None,
            animation: None,
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                edge_indices: None,
                index_start: 0,
                index_count: count,
                material_slot: 0,
                uv1_available: false,
                tangent_tex_coord: 0,
                volume_transform: None,
                default_material: None,
            }],
        }
    })
    .clone()
}
