//! 网格图元的唯一冷准入；先验地址，再读取pair端点。
use super::super::RenderPrimitiveBinding as Primitive;
use super::{RenderMeshAsset, RenderMeshValidationError};
impl RenderMeshAsset {
    pub fn validate(&self) -> Result<(), RenderMeshValidationError> {
        if self.key.trim().is_empty() {
            return Err(RenderMeshValidationError::EmptyKey);
        }
        // 旧Surface空三角的错误分类保持；Native零三角与Point typed准入继续走各自分支。
        if self.vertices.is_empty()
            || self.indices.is_empty() && self.submeshes.iter().all(|s| s.primitive.is_surface())
            || !self.indices.len().is_multiple_of(3)
        {
            return Err(RenderMeshValidationError::InvalidTopology);
        }
        if self
            .indices
            .iter()
            .any(|index| *index as usize >= self.vertices.len())
        {
            return Err(RenderMeshValidationError::IndexOutOfBounds);
        }
        if self.vertices.iter().any(|vertex| {
            vertex
                .position
                .iter()
                .chain(&vertex.normal)
                .chain(&vertex.uv)
                .chain(&vertex.tangent)
                .any(|value| !value.is_finite())
        }) {
            return Err(RenderMeshValidationError::NonFiniteVertex);
        }
        if self.uv1.as_ref().is_some_and(|uv| {
            uv.len() != self.vertices.len() || uv.iter().flatten().any(|v| !v.is_finite())
        }) {
            return Err(RenderMeshValidationError::InvalidUv1);
        }
        if self.submeshes.is_empty() {
            return Err(RenderMeshValidationError::MissingSubmeshes);
        }
        let mut expected_start = 0;
        for submesh in &self.submeshes {
            if let Some(transform) = &submesh.volume_transform {
                transform
                    .validate()
                    .map_err(|_| RenderMeshValidationError::InvalidVolumeTransform)?;
            }
            let end = submesh
                .index_start
                .checked_add(submesh.index_count)
                .ok_or(RenderMeshValidationError::InvalidSubmesh)?;
            if submesh.tangent_tex_coord > 1
                || submesh.uv1_available && self.uv1.is_none()
                || submesh.tangent_tex_coord == 1 && !submesh.uv1_available
            {
                return Err(RenderMeshValidationError::InvalidUv1);
            }
            if submesh.index_start != expected_start
                || !submesh.index_start.is_multiple_of(3)
                || !submesh.index_count.is_multiple_of(3)
                || end as usize > self.indices.len()
            {
                return Err(RenderMeshValidationError::InvalidSubmesh);
            }
            match submesh.primitive {
                Primitive::Surface | Primitive::SurfaceContours { .. }
                    if submesh.index_count == 0 =>
                {
                    return Err(RenderMeshValidationError::InvalidSubmesh);
                }
                Primitive::AuthoredLinesNative => {
                    let edges = submesh
                        .edge_indices
                        .as_deref()
                        .ok_or(RenderMeshValidationError::InvalidEdgeTopology)?;
                    if submesh.index_count != 0 || edges.is_empty() {
                        return Err(RenderMeshValidationError::InvalidEdgeTopology);
                    }
                    if self.animation.is_some() {
                        return Err(RenderMeshValidationError::UnsupportedPrimitive);
                    }
                }
                Primitive::PointMarkersUnsupported => {
                    return Err(RenderMeshValidationError::UnsupportedPrimitive);
                }
                Primitive::SurfaceContours { side_mask } => {
                    if !(1..=7).contains(&side_mask)
                        || self.animation.is_some()
                        || self.indices[submesh.index_start as usize..end as usize]
                            .as_chunks::<3>()
                            .0
                            .iter()
                            .any(|t| {
                                !t[0].is_multiple_of(3)
                                    || t[0].checked_add(1) != Some(t[1])
                                    || t[0].checked_add(2) != Some(t[2])
                            })
                    {
                        return Err(RenderMeshValidationError::UnsupportedPrimitive);
                    }
                }
                Primitive::Surface => {}
            }
            if submesh.edge_indices.as_ref().is_some_and(|edges| {
                !edges.len().is_multiple_of(2)
                    || edges
                        .iter()
                        .any(|index| *index as usize >= self.vertices.len())
            }) {
                return Err(RenderMeshValidationError::InvalidEdgeTopology);
            }
            if submesh.primitive.is_authored_line()
                && submesh
                    .edge_indices
                    .as_deref()
                    .unwrap()
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .any(|pair| {
                        self.vertices[pair[0] as usize].position
                            == self.vertices[pair[1] as usize].position
                    })
            {
                return Err(RenderMeshValidationError::InvalidEdgeTopology);
            }
            expected_start = end;
        }
        if expected_start as usize != self.indices.len() {
            return Err(RenderMeshValidationError::InvalidSubmesh);
        }
        if let Some(animation) = &self.animation {
            animation
                .validate(&self.vertices, &self.indices, &self.submeshes)
                .map_err(|_| RenderMeshValidationError::InvalidAnimation)?;
        }
        Ok(())
    }
}
