//! 不创建设备的逐页地址合同；单Buffer上限不限制所有页的聚合字节。
mod gpu;
use super::plan::same_bytes;
use super::validation::{check_limits, describe};
use super::GeometryPageCapacity;
use crate::canvas_wgpu::scene::mesh::{GeometryCpuPage, SceneVertex};
use bytemuck::Zeroable;

fn page(vertices: usize, indices: Vec<u32>) -> GeometryCpuPage {
    GeometryCpuPage {
        surface_offset: 0,
        depth_offset: 0,
        positions: Vec::new(),
        source_vertices: None,
        vertices: vec![SceneVertex::zeroed(); vertices],
        indices,
    }
}

#[test]
fn reuse_compares_actual_vertex_bits_and_all_index_words() {
    let original = page(3, vec![0, 1, 2]);
    let mut next = page(3, vec![0, 1, 2]);
    assert!(same_bytes(&original, &next));
    next.vertices[0].position[0] = -0.0;
    assert!(
        !same_bytes(&original, &next),
        "浮点值相等不能替代实际字节相等"
    );
    next.vertices[0].position[0] = 0.0;
    next.indices[1] = 2;
    assert!(!same_bytes(&original, &next));
}

#[test]
fn separate_actual_pages_may_exceed_one_buffer_limit_in_aggregate() {
    // 一页真实VB为3×72=216B，IB=12B；两页VB432B可超过单Buffer216B上限。
    let limits = wgpu::Limits {
        max_buffer_size: 216,
        ..Default::default()
    };
    let page = page(3, vec![0, 1, 2]);
    let (capacity, used) = describe(&limits, &page).unwrap();
    assert_eq!(
        capacity,
        GeometryPageCapacity {
            vertices: 216,
            indices: 12
        }
    );
    assert_eq!(used, [216, 12]);
    assert!(capacity.vertices * 2 > limits.max_buffer_size);
    assert!(check_limits(&limits, capacity).is_ok());
}

#[test]
fn invalid_index_or_one_oversized_page_is_rejected_before_creation() {
    let limits = wgpu::Limits {
        max_buffer_size: 192,
        ..Default::default()
    };
    assert!(describe(&limits, &page(3, vec![0, 1, 3])).is_err());
    assert!(describe(&limits, &page(4, vec![0, 1, 2])).is_err());
    let (capacity, used) = describe(&limits, &page(0, Vec::new())).unwrap();
    assert_eq!(
        capacity,
        GeometryPageCapacity {
            vertices: 4,
            indices: 4
        }
    );
    assert_eq!(used, [0, 0]);
}

#[test]
fn compact_stream_is_charged_in_index_lease_and_reuse_identity() {
    let mut a = page(3, vec![0, 1, 2, 0, 1, 2]);
    let mut b = page(3, vec![0, 1, 2, 0, 1, 2]);
    let mut limits = wgpu::Limits::default();
    a.depth_offset = 3;
    b.depth_offset = 3;
    a.positions = vec![[0.; 3]; 3];
    assert!(!same_bytes(&a, &b));
    let bytes = 3 * size_of::<SceneVertex>() as u64;
    limits.max_buffer_size = bytes;
    let (cap, used) = describe(&limits, &a).unwrap();
    assert_eq!(cap.vertices, bytes);
    assert_eq!(used, [bytes, 60]);
    assert_eq!(cap.indices, 60);
    limits.max_buffer_size -= 1;
    assert!(describe(&limits, &a).is_err());
    a.positions.pop();
    assert!(describe(&wgpu::Limits::default(), &a).is_err());
}
