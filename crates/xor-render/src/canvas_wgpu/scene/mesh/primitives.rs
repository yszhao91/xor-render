//! 不随场景变化的基础几何缓存。

use crate::canvas_wgpu::primitive_geometry::{CUBE_SIZE, PLANE_SIZE, SPHERE_RADIUS};
use crate::{MeshBuilder, canvas_scene::CanvasSceneShape};

/// 缓存不会随场景变化的基础网格，稳定帧只复用 GPU 缓冲。
pub(in crate::canvas_wgpu::scene) struct PrimitiveMeshes {
    cube: (Vec<crate::Vertex>, Vec<u32>),
    sphere: (Vec<crate::Vertex>, Vec<u32>),
    plane: (Vec<crate::Vertex>, Vec<u32>),
}

impl PrimitiveMeshes {
    pub(in crate::canvas_wgpu::scene) fn new() -> Self {
        Self {
            cube: MeshBuilder::cube(CUBE_SIZE),
            sphere: MeshBuilder::sphere(SPHERE_RADIUS, 24, 16),
            plane: MeshBuilder::plane(PLANE_SIZE),
        }
    }

    /// 唯一primitive目录及真实Vec容量，profile与Renderer同Arc共持。
    pub(in crate::canvas_wgpu::scene) fn capacity_bytes(&self) -> u64 {
        std::mem::size_of::<Self>() as u64
            + [&self.cube, &self.sphere, &self.plane]
                .into_iter()
                .map(|(v, i)| {
                    v.capacity() as u64 * std::mem::size_of::<crate::Vertex>() as u64
                        + i.capacity() as u64 * 4
                })
                .sum::<u64>()
    }
    pub(in crate::canvas_wgpu::scene) fn get(
        &self,
        shape: CanvasSceneShape,
    ) -> &(Vec<crate::Vertex>, Vec<u32>) {
        match shape {
            CanvasSceneShape::Cube => &self.cube,
            CanvasSceneShape::Sphere => &self.sphere,
            CanvasSceneShape::Plane => &self.plane,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primitive_query_bounds_cover_the_actual_cached_renderer_vertices() {
        let meshes = PrimitiveMeshes::new();
        for shape in [
            CanvasSceneShape::Cube,
            CanvasSceneShape::Sphere,
            CanvasSceneShape::Plane,
        ] {
            let (min, max) = crate::canvas_wgpu::primitive_geometry::local_bounds(shape);
            for vertex in &meshes.get(shape).0 {
                for axis in 0..3 {
                    assert!(
                        vertex.position[axis] >= min[axis] && vertex.position[axis] <= max[axis],
                        "真实顶点必须被查询边界包含：{shape:?} {:?}",
                        vertex.position
                    );
                }
            }
        }
    }
}
