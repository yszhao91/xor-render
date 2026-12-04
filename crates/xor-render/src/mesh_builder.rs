#[path = "mesh_builder/sphere.rs"]
mod sphere;
use crate::Vertex;

/// Mesh builder for creating basic geometric shapes
pub struct MeshBuilder;

impl MeshBuilder {
    /// Create a cube mesh with given size
    pub fn cube(size: f32) -> (Vec<Vertex>, Vec<u32>) {
        let half = size * 0.5;

        let vertices = vec![
            // Front face
            Vertex::new(
                [-half, -half, half],
                [0.0, 0.0, 1.0],
                [0.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, -half, half],
                [0.0, 0.0, 1.0],
                [1.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, half, half],
                [0.0, 0.0, 1.0],
                [1.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [-half, half, half],
                [0.0, 0.0, 1.0],
                [0.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            // Back face
            Vertex::new(
                [half, -half, -half],
                [0.0, 0.0, -1.0],
                [0.0, 0.0],
                [-1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [-half, -half, -half],
                [0.0, 0.0, -1.0],
                [1.0, 0.0],
                [-1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [-half, half, -half],
                [0.0, 0.0, -1.0],
                [1.0, 1.0],
                [-1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, half, -half],
                [0.0, 0.0, -1.0],
                [0.0, 1.0],
                [-1.0, 0.0, 0.0, 1.0],
            ),
            // Top face
            Vertex::new(
                [-half, half, half],
                [0.0, 1.0, 0.0],
                [0.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, half, half],
                [0.0, 1.0, 0.0],
                [1.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, half, -half],
                [0.0, 1.0, 0.0],
                [1.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [-half, half, -half],
                [0.0, 1.0, 0.0],
                [0.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            // Bottom face
            Vertex::new(
                [-half, -half, -half],
                [0.0, -1.0, 0.0],
                [0.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, -half, -half],
                [0.0, -1.0, 0.0],
                [1.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, -half, half],
                [0.0, -1.0, 0.0],
                [1.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [-half, -half, half],
                [0.0, -1.0, 0.0],
                [0.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            // Right face
            Vertex::new(
                [half, -half, half],
                [1.0, 0.0, 0.0],
                [0.0, 0.0],
                [0.0, 0.0, -1.0, 1.0],
            ),
            Vertex::new(
                [half, -half, -half],
                [1.0, 0.0, 0.0],
                [1.0, 0.0],
                [0.0, 0.0, -1.0, 1.0],
            ),
            Vertex::new(
                [half, half, -half],
                [1.0, 0.0, 0.0],
                [1.0, 1.0],
                [0.0, 0.0, -1.0, 1.0],
            ),
            Vertex::new(
                [half, half, half],
                [1.0, 0.0, 0.0],
                [0.0, 1.0],
                [0.0, 0.0, -1.0, 1.0],
            ),
            // Left face
            Vertex::new(
                [-half, -half, -half],
                [-1.0, 0.0, 0.0],
                [0.0, 0.0],
                [0.0, 0.0, 1.0, 1.0],
            ),
            Vertex::new(
                [-half, -half, half],
                [-1.0, 0.0, 0.0],
                [1.0, 0.0],
                [0.0, 0.0, 1.0, 1.0],
            ),
            Vertex::new(
                [-half, half, half],
                [-1.0, 0.0, 0.0],
                [1.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
            ),
            Vertex::new(
                [-half, half, -half],
                [-1.0, 0.0, 0.0],
                [0.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
            ),
        ];

        #[rustfmt::skip]
        let indices = vec![
            0, 1, 2, 2, 3, 0,       // Front
            4, 5, 6, 6, 7, 4,       // Back
            8, 9, 10, 10, 11, 8,    // Top
            12, 13, 14, 14, 15, 12, // Bottom
            16, 17, 18, 18, 19, 16, // Right
            20, 21, 22, 22, 23, 20, // Left
        ];

        (vertices, indices)
    }

    /// Create a plane mesh with given size
    pub fn plane(size: f32) -> (Vec<Vertex>, Vec<u32>) {
        let half = size * 0.5;

        let vertices = vec![
            Vertex::new(
                [-half, 0.0, -half],
                [0.0, 1.0, 0.0],
                [0.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, 0.0, -half],
                [0.0, 1.0, 0.0],
                [1.0, 0.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [half, 0.0, half],
                [0.0, 1.0, 0.0],
                [1.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
            Vertex::new(
                [-half, 0.0, half],
                [0.0, 1.0, 0.0],
                [0.0, 1.0],
                [1.0, 0.0, 0.0, 1.0],
            ),
        ];

        // 逆时针绕序朝向 +Y，保证默认背面剔除下从地面上方可见。
        let indices = vec![0, 2, 1, 2, 0, 3];

        (vertices, indices)
    }
}

#[cfg(test)]
#[path = "mesh_builder/tests.rs"]
mod tests;
