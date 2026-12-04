//! 安全Rust MikkTSpace适配；结果属于面角，禁止按旧顶点索引覆盖或平均。
use super::VertexData;
use bevy_mikktspace::{Geometry, TangentSpace};
mod completion;
mod precision;
pub(super) use completion::complete;

struct TangentGeometry<'a> {
    vertices: &'a VertexData,
    indices: &'a [u32],
    result: Vec<Option<[f32; 4]>>,
}

impl TangentGeometry<'_> {
    fn vertex(&self, face: usize, corner: usize) -> usize {
        self.indices[face * 3 + corner] as usize
    }
}

impl Geometry for TangentGeometry<'_> {
    fn num_faces(&self) -> usize {
        self.indices.len() / 3
    }
    fn num_vertices_of_face(&self, _face: usize) -> usize {
        3
    }
    fn position(&self, face: usize, corner: usize) -> [f32; 3] {
        self.vertices.positions[self.vertex(face, corner)]
    }
    fn normal(&self, face: usize, corner: usize) -> [f32; 3] {
        self.vertices.normals[self.vertex(face, corner)]
    }
    fn tex_coord(&self, face: usize, corner: usize) -> [f32; 2] {
        self.vertices.uvs[self.vertex(face, corner)]
    }
    fn set_tangent(&mut self, tangent: Option<TangentSpace>, face: usize, corner: usize) {
        self.result[face * 3 + corner] = tangent.map(|value| value.tangent_encoded());
    }
}

pub(super) fn generate(vertices: &VertexData, indices: &[u32]) -> Vec<Option<[f32; 4]>> {
    let mut geometry = TangentGeometry {
        vertices,
        indices,
        result: vec![None; indices.len()],
    };
    // 发布API当前错误枚举为空；未产生切线的退化面角仍以None交由Cook显式诊断。
    bevy_mikktspace::generate_tangents(&mut geometry).unwrap();
    geometry.result
}
