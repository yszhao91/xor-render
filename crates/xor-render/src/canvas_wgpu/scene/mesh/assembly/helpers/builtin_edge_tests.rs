//! 真实内建装配路径的模型边Oracle；表面三角、导入网格语义与顶点重定位不变。

use super::*;
use std::collections::BTreeSet;

fn canonical_edge(mut a: [u32; 3], mut b: [u32; 3]) -> ([u32; 3], [u32; 3]) {
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    (a, b)
}

fn verify_semantic_edges(output: &SceneMesh, slice: &GeometrySlice, count: usize) {
    let edges = &output.indices[slice.submeshes[0].edge_indices.start as usize
        ..slice.submeshes[0].edge_indices.end as usize];
    assert_eq!(edges.len(), count * 2);
    let mut unique = BTreeSet::new();
    for [a, b] in edges.as_chunks::<2>().0 {
        let a = output.vertices[*a as usize].position;
        let b = output.vertices[*b as usize].position;
        assert_eq!(
            (0..3).filter(|&axis| a[axis] != b[axis]).count(),
            1,
            "内建Cube/Plane模型边必须沿唯一坐标轴，不能出现三角化对角线"
        );
        assert!(
            unique.insert(canonical_edge(a.map(f32::to_bits), b.map(f32::to_bits))),
            "共享面之间的模型边不能重复提交"
        );
    }
    assert_eq!(unique.len(), count);
}

#[test]
fn actual_cube_assembly_has_twelve_model_edges_and_keeps_twelve_surface_triangles() {
    let primitives = PrimitiveMeshes::new();
    let mut output = SceneMesh::default();
    let slice = append_geometry(&mut output, CanvasSceneShape::Cube, None, &primitives);
    assert_eq!(output.vertices.len(), 24);
    assert_eq!(slice.submeshes[0].indices, 0..36);
    assert_eq!(
        &output.indices[..36],
        primitives.get(CanvasSceneShape::Cube).1.as_slice()
    );
    verify_semantic_edges(&output, &slice, 12);
}

#[test]
fn actual_plane_assembly_has_only_four_boundary_edges_and_keeps_two_triangles() {
    let primitives = PrimitiveMeshes::new();
    let mut output = SceneMesh::default();
    let slice = append_geometry(&mut output, CanvasSceneShape::Plane, None, &primitives);
    assert_eq!(output.vertices.len(), 4);
    assert_eq!(slice.submeshes[0].indices, 0..6);
    assert_eq!(
        &output.indices[..6],
        primitives.get(CanvasSceneShape::Plane).1.as_slice()
    );
    verify_semantic_edges(&output, &slice, 4);
}

#[test]
fn builtin_edges_rebase_to_actual_vertex_tail_without_changing_prior_geometry() {
    let primitives = PrimitiveMeshes::new();
    let mut output = SceneMesh::default();
    append_geometry(&mut output, CanvasSceneShape::Plane, None, &primitives);
    let previous_indices = output.indices.clone();
    let previous_vertices = output.vertices.len();
    let slice = append_geometry(&mut output, CanvasSceneShape::Cube, None, &primitives);
    assert_eq!(
        &output.indices[..previous_indices.len()],
        previous_indices.as_slice()
    );
    let edges = &output.indices[slice.submeshes[0].edge_indices.start as usize
        ..slice.submeshes[0].edge_indices.end as usize];
    assert!(
        edges
            .iter()
            .all(|index| (*index as usize) >= previous_vertices
                && (*index as usize) < output.vertices.len())
    );
    verify_semantic_edges(&output, &slice, 12);
}

#[test]
fn imported_plain_triangle_mesh_still_uses_original_triangle_edge_semantics() {
    use crate::production::{RenderMeshVertex, RenderSubmesh};
    let primitives = PrimitiveMeshes::new();
    let source = primitives.get(CanvasSceneShape::Plane);
    let asset = RenderMeshAsset {
        key: "arbitrary_source".into(),
        revision: 1,
        vertices: source
            .0
            .iter()
            .map(|v| RenderMeshVertex {
                position: v.position,
                normal: v.normal,
                uv: v.uv,
                tangent: v.tangent,
            })
            .collect::<Vec<_>>()
            .into(),
        indices: source.1.clone().into(),
        uv1: None,
        animation: None,
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            edge_indices: None,
            index_start: 0,
            index_count: 6,
            material_slot: 0,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
            default_material: None,
        }],
    };
    let mut output = SceneMesh::default();
    let slice = append_geometry(
        &mut output,
        CanvasSceneShape::Plane,
        Some(&asset),
        &primitives,
    );
    let edges = &output.indices[slice.submeshes[0].edge_indices.start as usize
        ..slice.submeshes[0].edge_indices.end as usize];
    assert_eq!(edges.len(), 10, "没有模型边来源的任意mesh仍保持5条三角边");
    assert!(edges.as_chunks::<2>().0.contains(&[0, 2]));
}
