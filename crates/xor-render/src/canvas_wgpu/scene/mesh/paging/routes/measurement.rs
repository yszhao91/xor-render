//! 冷装配的测试统计。按真实容量而非计划长度记录。
use super::SceneMesh;
pub(super) fn report(
    mesh: &SceneMesh,
    plan_capacity: usize,
    empty: bool,
    planning_ns: u64,
    packing_started: web_time::Instant,
    cpu_capacity: u64,
) {
    let directory_bytes =
        mesh.geometry_pages.capacity() as u64 * size_of::<super::super::GeometryCpuPage>() as u64;
    let vertex_stride = std::mem::size_of::<super::super::super::SceneVertex>() as u64;
    let packed_vertices = mesh
        .geometry_pages
        .iter()
        .map(|p| p.vertices.len() as u64)
        .sum::<u64>();
    let packed_indices = mesh
        .geometry_pages
        .iter()
        .map(|p| p.indices.len() as u64)
        .sum::<u64>();
    let packed_source_maps = mesh
        .geometry_pages
        .iter()
        .map(|p| p.source_vertices.as_ref().map_or(0, |s| s.len() as u64))
        .sum::<u64>();
    eprintln!(
            "精确两遍分页CPU：planning_ns={planning_ns} packing_ns={} total_ns={} source_v_len={} source_v_cap={} source_i_len={} source_i_cap={} source_bytes={} packed_v_len={packed_vertices} packed_i_len={packed_indices} packed_map_len={packed_source_maps} packed_buffer_logical_bytes={} packed_capacity={} page_descriptor_bytes={directory_bytes} pages={} plan_capacity={} scratch={}；source与packed为不同预算域，GPU/RSS/全冷峰未测",
            crate::canvas_wgpu::scene::elapsed_ns(packing_started),
            mesh.geometry_paging_cpu_ns,
            mesh.vertices.len(),
            mesh.vertices.capacity(),
            mesh.indices.len(),
            mesh.indices.capacity(),
            mesh.vertices.capacity() as u64 * vertex_stride + mesh.indices.capacity() as u64 * 4,
            packed_vertices * vertex_stride
                + (packed_indices + packed_source_maps) * 4
                + mesh
                    .geometry_pages
                    .iter()
                    .map(|p| size_of_val(p.positions.as_slice()) as u64)
                    .sum::<u64>(),
            cpu_capacity,
            mesh.geometry_pages.len(),
            plan_capacity * std::mem::size_of::<[usize; 2]>(),
            if empty {
                0
            } else {
                mesh.vertices.len() * 12
            }
        );
    for (i, page) in mesh.geometry_pages.iter().enumerate() {
        eprintln!(
                "physical_page={i} vertices_len={} vertices_cap={} indices_len={} indices_cap={} source_map_len={} source_map_cap={}",
                page.vertices.len(),
                page.vertices.capacity(),
                page.indices.len(),
                page.indices.capacity(),
                page.source_vertices.as_ref().map_or(0, |v| v.len()),
                page.source_vertices.as_ref().map_or(0, |v| v.capacity())
            );
    }
}
