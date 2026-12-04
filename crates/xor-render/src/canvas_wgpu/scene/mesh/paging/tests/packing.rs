use super::*;

#[test]
fn split_keeps_complete_primitives_attributes_winding_and_edges_once() {
    let original = vec![0, 1, 2, 3, 4, 5, 0, 1, 1, 2, 0, 2, 3, 4, 4, 5, 3, 5];
    let mut mesh = fixture(6, original.clone(), vec![batch(0..6, 6..18, 0)]);
    let cpu_vertices = bytemuck::cast_slice::<_, u8>(&mesh.vertices).to_vec();
    pack(&mut mesh, 216).unwrap();
    assert!(mesh.base_fragments[0].end > 1);
    assert_eq!(source(&mesh, 0, true), original[..6]);
    assert_eq!(source(&mesh, 0, false), original[6..]);
    assert_eq!(mesh.indices, original);
    assert_eq!(bytemuck::cast_slice::<_, u8>(&mesh.vertices), cpu_vertices);
    assert_eq!(
        mesh.geometry_page_cpu_capacity_bytes,
        mesh.geometry_pages
            .iter()
            .map(|page| (page.vertices.capacity() * 72 + page.indices.capacity() * 4) as u64)
            .sum::<u64>()
            + mesh.geometry_pages.capacity() as u64 * std::mem::size_of::<GeometryCpuPage>() as u64
    );
    for page in &mesh.geometry_pages {
        assert!(page.vertices.len() * 72 <= 216 && page.indices.len() * 4 <= 216);
        for vertex in &page.vertices {
            assert_eq!(
                bytemuck::bytes_of(vertex),
                bytemuck::bytes_of(&mesh.vertices[vertex.position[0] as usize])
            );
        }
    }
}

#[test]
fn complete_geometry_prefers_new_page_over_unnecessary_fragmentation() {
    let mut mesh = fixture(
        7,
        vec![0, 1, 2, 3, 4, 5, 3, 5, 6],
        vec![batch(0..3, 3..3, 0), batch(3..9, 9..9, 1)],
    );
    pack(&mut mesh, 384).unwrap();
    assert_eq!(mesh.base_fragments, [0..1, 1..2]);
    assert_ne!(
        mesh.base_bins[0].geometry.page,
        mesh.base_bins[1].geometry.page
    );
    assert_eq!(source(&mesh, 1, true), [3, 4, 5, 3, 5, 6]);
}

#[test]
fn shared_global_geometry_reuses_physical_addresses_without_source_clones() {
    let mut mesh = fixture(
        6,
        vec![0, 1, 2, 3, 4, 5],
        vec![batch(0..6, 6..6, 0), batch(0..6, 6..6, 1)],
    );
    let before = mesh.instances.clone();
    pack(&mut mesh, 216).unwrap();
    assert_eq!(mesh.geometry_pages.len(), 2);
    assert_eq!(mesh.base_fragments, [0..2, 2..4]);
    for i in 0..2 {
        assert_eq!(mesh.base_bins[i].geometry, mesh.base_bins[i + 2].geometry);
    }
    assert_eq!(mesh.instances, before);
}

#[test]
fn edge_only_and_empty_geometry_keep_explicit_owner_without_fake_triangles() {
    let mut mesh = fixture(
        2,
        vec![0, 1],
        vec![batch(0..0, 0..2, 0), batch(2..2, 2..2, 1)],
    );
    // 线列表保留两个完整顶点：2×72=144B；IB为2×4=8B。
    pack(&mut mesh, 144).unwrap();
    assert_eq!(source(&mesh, 0, false), [0, 1]);
    assert!(
        mesh.base_bins
            .iter()
            .all(|bin| bin.geometry.triangles.is_empty())
    );
    assert_eq!(mesh.base_fragments, [0..1, 1..2]);
    assert!(mesh.base_bins[1].geometry.edges.is_empty());
    let mut empty = fixture(0, vec![], vec![batch(0..0, 0..0, 0)]);
    pack(&mut empty, 4).unwrap();
    assert_eq!(
        empty.page_extents,
        [GeometryPageExtent {
            vertices: 0,
            indices: 0
        }]
    );
}

#[test]
fn rejects_incomplete_primitive_bad_vertex_and_too_small_page_without_publication() {
    for (indices, range, cap) in [
        (vec![0, 1], 0..2, 216),
        (vec![0, 1, 9], 0..3, 216),
        (vec![0, 1, 2], 0..3, 128),
    ] {
        let mut mesh = fixture(3, indices, vec![batch(range, 0..0, 0)]);
        assert!(pack(&mut mesh, cap).is_err());
        assert!(mesh.geometry_pages.is_empty() && mesh.base_bins.is_empty());
    }
}

#[test]
fn cpu_page_prepare_quota_accounts_all_new_vertex_and_index_elements_before_publication() {
    let input = || fixture(6, vec![0, 1, 2, 3, 4, 5], vec![batch(0..6, 6..6, 0)]);
    let mut measured = input();
    pack(&mut measured, 216).unwrap();
    // 逻辑元素456B之外，冷峰值还包含Vec实际容量；不能用len冒充已付capacity。
    let buffer_bytes = measured
        .geometry_pages
        .iter()
        .map(|p| (p.vertices.capacity() * 72 + p.indices.capacity() * 4) as u64)
        .sum::<u64>();
    let bytes = buffer_bytes
        + measured.geometry_pages.capacity() as u64 * std::mem::size_of::<GeometryCpuPage>() as u64;
    assert!(bytes >= 456);
    assert_eq!(measured.geometry_page_cpu_capacity_bytes, bytes);
    let mut mesh = input();
    // 第一遍还保来源目录以及page-plan旧→新搬迁，第二遍页容量不会隐式倍增。
    let source_plan = 4 * 4 + std::mem::size_of::<usize>() as u64;
    let plan_transition = 3 * 2 * std::mem::size_of::<usize>() as u64;
    let plan_peak = buffer_bytes + 6 * 12 + source_plan + plan_transition;
    let replay_peak = bytes + 6 * 12 + 2 * 2 * std::mem::size_of::<usize>() as u64;
    let joint = plan_peak.max(replay_peak);
    assert!(pack_with_limit(&mut mesh, 216, joint - 1).is_err());
    assert!(mesh.geometry_pages.is_empty() && mesh.base_bins.is_empty());
    pack_with_limit(&mut mesh, 216, joint).unwrap();
    assert_eq!(mesh.geometry_pages.len(), 2);
}
