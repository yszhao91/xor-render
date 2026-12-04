//! 独立冷分页分域测量；原生产pack输出必须完整，默认不运行大输入。
use super::*;
#[test]
#[ignore = "独立CPU冷分页计时：实际250k三角，需根统一执行并记录构建配置"]
fn paging_cold_prepare_actual_domain_timing_and_full_topology() {
    let triangles = 250_000u32;
    let mut indices = Vec::with_capacity(triangles as usize * 3);
    for i in 0..triangles {
        indices.extend_from_slice(&[i, i + 1, i + 2]);
    }
    let mut mesh = fixture(
        triangles + 2,
        indices,
        vec![batch(0..triangles * 3, triangles * 3..triangles * 3, 0)],
    );
    let started = web_time::Instant::now();
    pack_with_limit(&mut mesh, 8 << 20, 128 << 20).unwrap();
    let outer = started.elapsed().as_nanos();
    assert!(mesh.geometry_paging_cpu_ns > 0);
    assert!(u128::from(mesh.geometry_paging_cpu_ns) <= outer);
    let restored = source(&mesh, 0, true);
    assert_eq!(restored.len(), triangles as usize * 3);
    assert_eq!(restored[0..3], [0, 1, 2]);
    assert_eq!(
        restored[restored.len() - 3..],
        [triangles - 1, triangles, triangles + 1]
    );
    eprintln!(
        "actual paging: triangles={triangles}, pages={}, cpu_ns={}, outer_ns={outer}, cpu_capacity_bytes={}",
        mesh.geometry_pages.len(),
        mesh.geometry_paging_cpu_ns,
        mesh.geometry_page_cpu_capacity_bytes
    );
}
