//! 所有可路由层的局部 AABB 并集；不能只用原网格包围粗层几何。
use super::{MeshLodFallback, ResolvedMeshLodChain};
use crate::production::RenderMeshAsset;

impl ResolvedMeshLodChain {
    pub(super) fn base(base: &RenderMeshAsset, reason: MeshLodFallback) -> Self {
        Self::new(vec![base.clone()], vec![0.0], Some(reason))
    }

    pub(super) fn new(
        meshes: Vec<RenderMeshAsset>,
        geometric_errors: Vec<f32>,
        fallback: Option<MeshLodFallback>,
    ) -> Self {
        let mut minimum = [f32::INFINITY; 3];
        let mut maximum = [f32::NEG_INFINITY; 3];
        for vertex in meshes.iter().flat_map(|mesh| mesh.vertices.iter()) {
            for axis in 0..3 {
                minimum[axis] = minimum[axis].min(vertex.position[axis]);
                maximum[axis] = maximum[axis].max(vertex.position[axis]);
            }
        }
        Self {
            meshes,
            geometric_errors,
            local_minimum: minimum,
            local_maximum: maximum,
            fallback,
        }
    }
}
