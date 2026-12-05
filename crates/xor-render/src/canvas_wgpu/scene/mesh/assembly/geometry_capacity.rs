//! 完整CPU逻辑几何的u32/准备额度预检；实际Device单Buffer上限只限制页。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn check_primitive(
    output: &SceneMesh,
    shape: CanvasSceneShape,
    mesh: &(Vec<crate::Vertex>, Vec<u32>),
    limit: u64,
) -> Result<(), CanvasRenderError> {
    let edges = if let Some(count) = super::super::edges::builtin_edge_index_count(shape) {
        count as u64
    } else {
        let mut edges = std::collections::BTreeSet::new();
        for triangle in mesh.1.as_chunks::<3>().0 {
            for (left, right) in [
                (triangle[0], triangle[1]),
                (triangle[1], triangle[2]),
                (triangle[2], triangle[0]),
            ] {
                if left != right {
                    edges.insert((left.min(right), left.max(right)));
                }
            }
        }
        (edges.len() as u64).checked_mul(2).ok_or_else(overflow)?
    };
    check_tail(
        output,
        mesh.0.len() as u64,
        (mesh.1.len() as u64)
            .checked_add(edges)
            .ok_or_else(overflow)?,
        limit,
    )
}

pub(super) fn check_gizmo(
    output: &SceneMesh,
    mode: CanvasGizmoMode,
    primitives: &PrimitiveMeshes,
    limit: u64,
) -> Result<(), CanvasRenderError> {
    let cube = primitives.get(CanvasSceneShape::Cube);
    let copies = if mode == CanvasGizmoMode::Rotate {
        96
    } else {
        6
    };
    check_tail(
        output,
        (cube.0.len() as u64)
            .checked_mul(copies)
            .ok_or_else(overflow)?,
        (cube.1.len() as u64)
            .checked_mul(copies)
            .ok_or_else(overflow)?,
        limit,
    )
}

fn check_tail(
    output: &SceneMesh,
    vertices: u64,
    indices: u64,
    limit: u64,
) -> Result<(), CanvasRenderError> {
    let vertices = (output.vertices.len() as u64)
        .checked_add(vertices)
        .ok_or_else(overflow)?;
    let indices = (output.indices.len() as u64)
        .checked_add(indices)
        .ok_or_else(overflow)?;
    for (count, stride, resource) in [
        (
            vertices,
            std::mem::size_of::<super::super::SceneVertex>() as u64,
            "LOD共享顶点",
        ),
        (indices, 4_u64, "LOD共享索引"),
    ] {
        let bytes = count.checked_mul(stride).ok_or_else(overflow)?;
        if count > u64::from(u32::MAX) || bytes > limit {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource,
                required_bytes: bytes,
                max_bytes: limit,
            });
        }
    }
    Ok(())
}

pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "LOD装配容量算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_preflight_charges_the_actual_gpu_vertex_stride() {
        // 比实际两个顶点少一字节必须拒绝；不能沿用旧布局的64B粗算。
        let required = 2 * std::mem::size_of::<super::super::super::SceneVertex>() as u64;
        assert!(matches!(
            check_tail(&SceneMesh::default(), 2, 0, required - 1),
            Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "LOD共享顶点",
                required_bytes,
                max_bytes,
            }) if required_bytes == required && max_bytes == required - 1
        ));
    }

    #[test]
    fn canonical_builtin_edges_charge_exact_index_capacity_and_reject_one_byte_less() {
        let primitives = PrimitiveMeshes::new();
        let mut output = SceneMesh::default();
        // 已有几何的索引尾足够大，使本测试真正触发索引而非顶点额度。
        append_mesh(
            &mut output.vertices,
            &mut output.indices,
            primitives.get(CanvasSceneShape::Plane),
            rcmg_core::Mat4::IDENTITY,
            [1.0; 4],
        );
        output.indices.resize(4098, 0);
        for (shape, expected_edges) in [(CanvasSceneShape::Cube, 24), (CanvasSceneShape::Plane, 8)]
        {
            let source = primitives.get(shape);
            let required = (output.indices.len() + source.1.len() + expected_edges) as u64 * 4;
            assert!(check_primitive(&output, shape, source, required).is_ok());
            assert!(matches!(check_primitive(&output,shape,source,required-1),
                Err(CanvasRenderError::SceneBufferCapacityExceeded {
                    resource:"LOD共享索引",required_bytes,max_bytes,
                }) if required_bytes==required && max_bytes==required-1));
        }
    }
}
