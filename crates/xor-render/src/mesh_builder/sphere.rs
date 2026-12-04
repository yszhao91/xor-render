//! 内置球体几何生成，与其余原语采用相同外侧正面合同。
use super::MeshBuilder;
use crate::Vertex;

impl MeshBuilder {
    /// 创建指定半径、经线段数与纬线层数的球面；外侧使用逆时针正面。
    pub fn sphere(radius: f32, segments: u32, rings: u32) -> (Vec<Vertex>, Vec<u32>) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        // 纬线与经线共享朝外法线；缝处复制 UV 顶点。
        for ring in 0..=rings {
            let phi = std::f32::consts::PI * ring as f32 / rings as f32;
            let sin_phi = phi.sin();
            let cos_phi = phi.cos();

            for segment in 0..=segments {
                let theta = 2.0 * std::f32::consts::PI * segment as f32 / segments as f32;
                let sin_theta = theta.sin();
                let cos_theta = theta.cos();

                let x = sin_phi * cos_theta;
                let y = cos_phi;
                let z = sin_phi * sin_theta;

                let position = [x * radius, y * radius, z * radius];
                let normal = [x, y, z];
                let uv = [segment as f32 / segments as f32, ring as f32 / rings as f32];
                let tangent = [-sin_theta, 0.0, cos_theta, 1.0];

                vertices.push(Vertex::new(position, normal, uv, tangent));
            }
        }

        // CCW 正面必须朝外，与法线、直接光、IBL 和阴影剔除保持一致。
        for ring in 0..rings {
            for segment in 0..segments {
                let current = ring * (segments + 1) + segment;
                let next = current + segments + 1;

                indices.push(current);
                indices.push(current + 1);
                indices.push(next);

                indices.push(current + 1);
                indices.push(next + 1);
                indices.push(next);
            }
        }

        (vertices, indices)
    }
}
