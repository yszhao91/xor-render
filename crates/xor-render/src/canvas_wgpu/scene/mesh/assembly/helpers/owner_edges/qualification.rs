//! 按作者边的精确索引邻接恢复其唯一平面owner。
use crate::production::{RenderMeshAsset, RenderSubmesh};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct OwnerPlane {
    origin: [f64; 3],
    normal: [f64; 3],
    tolerance: f64,
}

pub(in crate::canvas_wgpu::scene::mesh::assembly) fn has_flat_surface_owner(
    mesh: &RenderMeshAsset,
    submesh: &RenderSubmesh,
) -> bool {
    if !submesh.primitive.is_surface() || submesh.index_count == 0 {
        return false;
    }
    let Some(edges) = submesh.edge_indices.as_deref() else {
        return false;
    };
    if edges.is_empty() || !edges.len().is_multiple_of(2) || !submesh.index_count.is_multiple_of(3)
    {
        return false;
    }
    let Some(end) = submesh.index_start.checked_add(submesh.index_count) else {
        return false;
    };
    let Some(triangle_indices) = mesh.indices.get(submesh.index_start as usize..end as usize)
    else {
        return false;
    };

    let mut side_owners = BTreeMap::new();
    for triangle in triangle_indices.as_chunks::<3>().0 {
        let owner = triangle_owner_plane(mesh, triangle);
        for (left, right) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            merge_side_owner(&mut side_owners, ordered(left, right), owner);
        }
    }

    edges.as_chunks::<2>().0.iter().all(|edge| {
        edge[0] != edge[1] && matches!(side_owners.get(&ordered(edge[0], edge[1])), Some(Some(_)))
    })
}

fn triangle_owner_plane(mesh: &RenderMeshAsset, triangle: &[u32; 3]) -> Option<OwnerPlane> {
    let [Some(a), Some(b), Some(c)] = triangle.map(|index| mesh.vertices.get(index as usize))
    else {
        return None;
    };
    if [a, b, c].iter().any(|vertex| {
        vertex
            .position
            .iter()
            .chain(vertex.normal.iter())
            .any(|component| !component.is_finite())
    }) {
        return None;
    }

    let origin = a.position.map(f64::from);
    let positions = [origin, b.position.map(f64::from), c.position.map(f64::from)];
    let normal = cross(
        subtract(positions[1], origin),
        subtract(positions[2], origin),
    );
    let normal_length = length(normal);
    if normal_length <= f64::EPSILON {
        return None;
    }
    let normal = normal.map(|component| component / normal_length);
    let bounds = positions.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |mut bounds, point| {
            for (axis, value) in point.iter().copied().enumerate() {
                bounds.0[axis] = bounds.0[axis].min(value);
                bounds.1[axis] = bounds.1[axis].max(value);
            }
            bounds
        },
    );
    let extent = (0..3)
        .map(|axis| bounds.1[axis] - bounds.0[axis])
        .fold(0.0_f64, f64::max);
    // 容差单位为uu；随三角局部尺寸变化，不随远离原点的平移放大。
    let tolerance = (extent * 2.0e-7).max(1.0e-6);
    let mut common_vertex_normal = None;
    for vertex in [a, b, c] {
        let position = vertex.position.map(f64::from);
        if dot(normal, subtract(position, origin)).abs() > tolerance {
            return None;
        }
        let vertex_normal = vertex.normal.map(f64::from);
        let vertex_normal_length = length(vertex_normal);
        if vertex_normal_length <= f64::EPSILON
            || dot(normal, vertex_normal).abs() / vertex_normal_length < 1.0 - 1.0e-5
            || common_vertex_normal.is_some_and(|previous| previous != vertex.normal)
        {
            return None;
        }
        common_vertex_normal = Some(vertex.normal);
    }
    Some(OwnerPlane {
        origin,
        normal,
        tolerance,
    })
}

fn merge_side_owner(
    owners: &mut BTreeMap<(u32, u32), Option<OwnerPlane>>,
    side: (u32, u32),
    candidate: Option<OwnerPlane>,
) {
    match owners.entry(side) {
        std::collections::btree_map::Entry::Vacant(entry) => {
            entry.insert(candidate);
        }
        std::collections::btree_map::Entry::Occupied(mut entry) => {
            let Some(previous) = *entry.get() else {
                return;
            };
            let Some(candidate) = candidate else {
                entry.insert(None);
                return;
            };
            if !same_owner_plane(previous, candidate) {
                entry.insert(None);
            }
        }
    }
}

fn same_owner_plane(left: OwnerPlane, right: OwnerPlane) -> bool {
    dot(left.normal, right.normal).abs() >= 1.0 - 1.0e-5
        && dot(left.normal, subtract(right.origin, left.origin)).abs()
            <= left.tolerance.max(right.tolerance)
}

fn subtract(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| left[axis] - right[axis])
}

fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn cross(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn length(vector: [f64; 3]) -> f64 {
    dot(vector, vector).sqrt()
}

fn ordered(left: u32, right: u32) -> (u32, u32) {
    (left.min(right), left.max(right))
}
