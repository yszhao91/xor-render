//! 仅从精确索引邻接和常量面法线识别可恢复的平面owner边。
mod qualification;

pub(in crate::canvas_wgpu::scene::mesh::assembly) use qualification::has_flat_surface_owner;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::{
        RenderMeshAsset, RenderMeshVertex, RenderPrimitiveBinding, RenderSubmesh,
    };
    use std::sync::Arc;

    fn asset(
        points: [[f32; 3]; 4],
        normals: [[f32; 3]; 4],
        edges: &[u32],
    ) -> (RenderMeshAsset, RenderSubmesh) {
        let vertices = points
            .into_iter()
            .zip(normals)
            .map(|(position, normal)| RenderMeshVertex {
                position,
                normal,
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .collect::<Vec<_>>();
        let mesh = RenderMeshAsset {
            key: "owner-plane-test".into(),
            revision: 1,
            vertices: Arc::from(vertices),
            indices: Arc::from([0, 1, 2, 0, 2, 3]),
            uv1: None,
            submeshes: Vec::new(),
            animation: None,
        };
        let submesh = RenderSubmesh {
            primitive: RenderPrimitiveBinding::Surface,
            edge_indices: Some(Arc::from(edges)),
            index_start: 0,
            index_count: 6,
            material_slot: 0,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
            default_material: None,
        };
        (mesh, submesh)
    }

    #[test]
    fn accepts_only_indexed_edges_on_a_planar_surface_with_matching_flat_normals() {
        let (mesh, submesh) = asset(
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            [[0.0, 0.0, 1.0]; 4],
            &[0, 1, 1, 2, 2, 3, 3, 0],
        );
        assert!(has_flat_surface_owner(&mesh, &submesh));
    }

    #[test]
    fn rejects_non_planar_geometry_even_when_authored_normals_are_flat() {
        let (mesh, submesh) = asset(
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.02],
            ],
            [[0.0, 0.0, 1.0]; 4],
            &[2, 3],
        );
        assert!(!has_flat_surface_owner(&mesh, &submesh));
    }

    #[test]
    fn rejects_edges_that_do_not_belong_to_surface_triangle_sides() {
        let (mesh, submesh) = asset(
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            [[0.0, 0.0, 1.0]; 4],
            &[1, 3],
        );
        assert!(!has_flat_surface_owner(&mesh, &submesh));
    }

    #[test]
    fn rejects_shaded_oriented_normals_that_do_not_match_owner_plane() {
        let (mesh, submesh) = asset(
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            [[0.0, 1.0, 0.0]; 4],
            &[0, 1],
        );
        assert!(!has_flat_surface_owner(&mesh, &submesh));
    }
}

#[cfg(test)]
#[path = "owner_edges_multi_submesh_tests.rs"]
mod multi_submesh_tests;
