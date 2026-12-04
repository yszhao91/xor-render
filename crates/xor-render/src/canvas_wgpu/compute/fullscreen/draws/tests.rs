use super::super::{GraphicsVertexAttribute, GraphicsVertexBinding, GraphicsVertexFormat};
use super::*;
fn layout() -> GraphicsVertexLayout {
    GraphicsVertexLayout {
        array_stride: 16,
        attributes: vec![GraphicsVertexAttribute {
            shader_location: 0,
            format: GraphicsVertexFormat::Float32x3,
            offset: 0,
        }],
    }
}
fn buffers() -> Vec<BufferShape> {
    vec![
        BufferShape {
            slot: 4,
            kind: ComputeBufferKind::Vertex,
            logical: 44,
            physical: 44,
            input: 0,
        },
        BufferShape {
            slot: 8,
            kind: ComputeBufferKind::Index,
            logical: 8,
            physical: 8,
            input: 1,
        },
    ]
}
fn vertices(size: u64) -> GraphicsDraw {
    GraphicsDraw {
        vertex_buffers: vec![GraphicsVertexBinding {
            slot: 0,
            buffer_slot: 4,
            offset: 0,
            size,
        }],
        kind: GraphicsDrawKind::Vertices {
            first_vertex: 0,
            vertex_count: 3,
        },
    }
}
#[test]
fn actual_vertex_fetch_uses_stride_and_last_attribute_instead_of_padding_or_vertex_count_only() {
    assert!(validate(&[layout()], &vertices(44), &buffers()).is_ok());
    assert!(validate(&[layout()], &vertices(43), &buffers()).is_err());
    let mut shifted = vertices(44);
    shifted.vertex_buffers[0].offset = 4;
    assert!(validate(&[layout()], &shifted, &buffers()).is_err());
    let mut overflow = vertices(44);
    overflow.kind = GraphicsDrawKind::Vertices {
        first_vertex: u32::MAX,
        vertex_count: 3,
    };
    assert!(validate(&[layout()], &overflow, &buffers()).is_err());
}
#[test]
fn index_offset_format_and_range_are_true_byte_slices_and_usage_cannot_be_faked() {
    let mut d = vertices(44);
    d.kind = GraphicsDrawKind::Indexed {
        buffer_slot: 8,
        offset: 2,
        size: 6,
        format: GraphicsIndexFormat::Uint16,
        first_index: 1,
        index_count: 2,
        base_vertex: -1,
    };
    let admitted = validate(&[layout()], &d, &buffers()).unwrap();
    assert!(admitted.uses_buffer(0) && admitted.uses_buffer(1));
    let mut wrong = buffers();
    wrong[1].kind = ComputeBufferKind::Storage;
    assert!(validate(&[layout()], &d, &wrong).is_err());
    d.kind = GraphicsDrawKind::Indexed {
        buffer_slot: 8,
        offset: 2,
        size: 6,
        format: GraphicsIndexFormat::Uint32,
        first_index: 0,
        index_count: 1,
        base_vertex: 0,
    };
    assert!(validate(&[layout()], &d, &buffers()).is_err());
    d.kind = GraphicsDrawKind::Indexed {
        buffer_slot: 8,
        offset: 0,
        size: 8,
        format: GraphicsIndexFormat::Uint32,
        first_index: 1,
        index_count: 1,
        base_vertex: 0,
    };
    assert!(validate(&[layout()], &d, &buffers()).is_ok());
}
#[test]
fn missing_duplicate_or_wrong_vertex_binding_and_storage_alias_are_refused() {
    let mut d = vertices(44);
    d.vertex_buffers.push(d.vertex_buffers[0]);
    assert!(validate(&[layout()], &d, &buffers()).is_err());
    d.vertex_buffers.clear();
    assert!(validate(&[layout()], &d, &buffers()).is_err());
    let mut b = buffers();
    b[0].kind = ComputeBufferKind::Storage;
    assert!(validate(&[layout()], &vertices(44), &b).is_err());
}
