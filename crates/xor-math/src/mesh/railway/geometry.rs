use super::super::IndexedTriangleMesh3;
use super::types::RailwayTrackError;

const WORLD_UP: [f64; 3] = [0.0, 1.0, 0.0];
const BOX_FACES: [[usize; 4]; 6] = [
    [0, 3, 2, 1],
    [4, 5, 6, 7],
    [0, 4, 7, 3],
    [1, 2, 6, 5],
    [0, 1, 5, 4],
    [3, 7, 6, 2],
];

#[derive(Clone, Copy)]
pub(super) struct TrackFrame {
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub forward: [f64; 3],
}

impl TrackFrame {
    pub fn from_direction(forward: [f64; 3]) -> Option<Self> {
        let right = unit(cross(WORLD_UP, forward))?;
        let up = unit(cross(forward, right))?;
        Some(Self { right, up, forward })
    }
}

pub(super) struct OrientedBox {
    pub center: [f64; 3],
    pub frame: TrackFrame,
    pub size: [f64; 3],
}

/// 将有界长方体追加到索引网格；轴按右、上、前组成右手局部标架。
pub(super) fn add_box(
    mesh: &mut IndexedTriangleMesh3,
    cuboid: OrientedBox,
    vertex_limit: usize,
) -> Result<(), RailwayTrackError> {
    let requested =
        mesh.vertices
            .len()
            .checked_add(8)
            .ok_or(RailwayTrackError::MeshVertexBudget {
                requested: usize::MAX,
                maximum: vertex_limit,
            })?;
    if requested > vertex_limit {
        return Err(RailwayTrackError::MeshVertexBudget {
            requested,
            maximum: vertex_limit,
        });
    }
    let base = mesh.vertices.len();
    let [sx, sy, sz] = cuboid.size;
    for (ax, ay, az) in [
        (-1.0, -1.0, -1.0),
        (1.0, -1.0, -1.0),
        (1.0, 1.0, -1.0),
        (-1.0, 1.0, -1.0),
        (-1.0, -1.0, 1.0),
        (1.0, -1.0, 1.0),
        (1.0, 1.0, 1.0),
        (-1.0, 1.0, 1.0),
    ] {
        let p = add(
            cuboid.center,
            add(
                scale(cuboid.frame.right, ax * sx * 0.5),
                add(
                    scale(cuboid.frame.up, ay * sy * 0.5),
                    scale(cuboid.frame.forward, az * sz * 0.5),
                ),
            ),
        );
        let vertex = [p[0] as f32, p[1] as f32, p[2] as f32];
        if vertex.iter().any(|value| !value.is_finite()) {
            return Err(RailwayTrackError::InvalidPath);
        }
        mesh.vertices.push(vertex);
    }
    for face in BOX_FACES {
        let a = base + face[0];
        let b = base + face[1];
        let c = base + face[2];
        let d = base + face[3];
        mesh.triangles.push([a, b, c]);
        mesh.triangles.push([a, c, d]);
    }
    Ok(())
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = norm(a);
    (length.is_finite() && length > 1.0e-10).then(|| scale(a, 1.0 / length))
}
