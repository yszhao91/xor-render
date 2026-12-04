//! 两遍计数/重播与历史HashMap完整逐字Oracle；计时不代替正确性和预算。
use super::super::packing::GeometryPacker;
use super::oracle;
use super::*;

type Replay = (
    Vec<GeometryCpuPage>,
    Vec<Vec<GeometryDrawAddress>>,
    f64,
    f64,
);
fn replay(
    source: &[SceneVertex],
    indices: &[u32],
    spans: &[(Range<u32>, Range<u32>)],
    bytes: u64,
    track: bool,
) -> Replay {
    let started = web_time::Instant::now();
    let mut planner = GeometryPacker::planner(source, indices, bytes, 256 << 20, track, 0).unwrap();
    for (tri, edge) in spans {
        let unused_addresses = planner.geometry(tri.clone(), edge.clone()).unwrap();
        assert!(
            unused_addresses.is_empty(),
            "计划阶段没有地址消费者，必须不分配返回地址目录"
        );
        assert_eq!(unused_addresses.capacity(), 0);
    }
    let plan = planner.finish_plan(true).unwrap();
    let planning_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = web_time::Instant::now();
    let mut actual = GeometryPacker::exact(
        source,
        indices,
        bytes,
        256 << 20,
        track,
        &plan,
        (plan.capacity() * std::mem::size_of::<[usize; 2]>()) as u64,
    )
    .unwrap();
    let mut addresses = Vec::new();
    for (tri, edge) in spans {
        addresses.push(actual.geometry(tri.clone(), edge.clone()).unwrap());
    }
    let pages = actual.finish(true).unwrap();
    let packing_ms = started.elapsed().as_secs_f64() * 1000.0;
    (pages, addresses, planning_ms, packing_ms)
}
fn compare(actual: &[GeometryCpuPage], expected: &[GeometryCpuPage]) {
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&a.vertices),
            bytemuck::cast_slice::<_, u8>(&b.vertices)
        );
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.source_vertices, b.source_vertices);
        assert_eq!(a.vertices.len(), a.vertices.capacity());
        assert_eq!(a.indices.len(), a.indices.capacity());
        if let Some(s) = &a.source_vertices {
            assert_eq!(s.len(), s.capacity());
        }
    }
}
#[test]
fn exact_two_pass_keeps_old_pages_addresses_skin_maps_repeats_degenerates_and_empty() {
    let source = vertices(71);
    let mut state = 31231_u32;
    let mut indices = Vec::new();
    for i in 0..2100 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let a = state % 71;
        indices.extend([a, if i % 4 == 0 { a } else { (a + 1) % 71 }, (a + 3) % 71]);
    }
    let edges = indices.len() as u32;
    for i in 0..250 {
        indices.extend([i % 71, (i + 1) % 71]);
    }
    let end = indices.len() as u32;
    let spans = vec![
        (0..300, edges..end),
        (300..6300, end..end),
        (end..end, end..end),
        (0..300, edges..end),
    ];
    for bytes in [216, 360, 1024, 1 << 20] {
        for track in [false, true] {
            let mut old =
                oracle::GeometryPacker::new(&source, &indices, bytes, u64::MAX, track).unwrap();
            let expected_addresses = spans
                .iter()
                .map(|(t, e)| old.geometry(t.clone(), e.clone()).unwrap())
                .collect::<Vec<_>>();
            let (actual, addresses, _, _) = replay(&source, &indices, &spans, bytes, track);
            assert_eq!(addresses, expected_addresses);
            compare(&actual, &old.finish(true).unwrap());
        }
    }
}
#[test]
fn exact_allocation_counts_plan_scratch_and_rejects_bad_plan_source_before_publish() {
    let source = vertices(3);
    let indices = [0, 1, 2];
    let plan = [[3, 3]];
    let descriptor = std::mem::size_of::<GeometryCpuPage>() as u64;
    let fee = 3 * 12 + 3 * 72 + 3 * 4 + 16 + descriptor;
    assert!(GeometryPacker::exact(&source, &indices, 216, fee - 1, false, &plan, 16).is_err());
    let mut exact = GeometryPacker::exact(&source, &indices, 216, fee, false, &plan, 16).unwrap();
    exact.geometry(0..3, 3..3).unwrap();
    assert_eq!(exact.finish(true).unwrap()[0].vertices.len(), 3);
    let bad_plan = [[2, 3]];
    let mut exact =
        GeometryPacker::exact(&source, &indices, 216, 1024, false, &bad_plan, 16).unwrap();
    assert!(exact.geometry(0..3, 3..3).is_err());
    let extra_indices = [[3, 6]];
    let mut exact =
        GeometryPacker::exact(&source, &indices, 216, 1024, false, &extra_indices, 16).unwrap();
    exact.geometry(0..3, 3..3).unwrap();
    assert!(exact.finish(true).is_err());
    let mut planner = GeometryPacker::planner(&source, &[0, 1, 3], 216, 1024, true, 0).unwrap();
    assert!(planner.geometry(0..3, 3..3).is_err());
    assert!(GeometryPacker::exact(&source, &indices, 216, 1024, true, &[[4, 3]], 16).is_err());
}

#[test]
fn exact_many_tiny_pages_charge_descriptor_capacity_at_every_allocation_gate() {
    let n = 63_u32;
    let source = vertices(n);
    let indices = (0..n).collect::<Vec<_>>();
    let mut planner = GeometryPacker::planner(&source, &indices, 216, 1 << 20, true, 0).unwrap();
    assert!(planner.geometry(0..n, n..n).unwrap().is_empty());
    let plan = planner.finish_plan(true).unwrap();
    assert_eq!(plan.len(), 21);
    let plan_bytes = (plan.capacity() * std::mem::size_of::<[usize; 2]>()) as u64;
    let descriptor = (plan.len() * std::mem::size_of::<GeometryCpuPage>()) as u64;
    let buffers = n as u64 * (72 + 4 + 4); // 每项VB/skin源映射/IB仅写一次。
    let tight = plan_bytes + descriptor + buffers + n as u64 * 12;
    let mut reject =
        GeometryPacker::exact(&source, &indices, 216, tight - 1, true, &plan, plan_bytes).unwrap();
    assert!(
        reject.geometry(0..n, n..n).is_err(),
        "最后一页在实际分配前拒绝，不能等末尾缩容"
    );
    let mut actual =
        GeometryPacker::exact(&source, &indices, 216, tight, true, &plan, plan_bytes).unwrap();
    let addresses = actual.geometry(0..n, n..n).unwrap();
    let pages = actual.finish(true).unwrap();
    assert_eq!(addresses.len(), 21);
    assert_eq!(pages.len(), pages.capacity());
    assert_eq!(pages.len(), 21);
    for p in &pages {
        assert_eq!(p.vertices.len(), 3);
        assert_eq!(p.indices.len(), 3);
        assert_eq!(p.source_vertices.as_ref().unwrap().len(), 3);
    }
}
#[test]
fn actual_250000_triangle_old_and_exact_two_pass_time_preserves_full_output() {
    let n = 250_000_u32;
    let source = vertices(n + 2);
    let indices = (0..n).flat_map(|i| [i, i + 1, i + 2]).collect::<Vec<_>>();
    let end = indices.len() as u32;
    let started = web_time::Instant::now();
    let mut old = oracle::GeometryPacker::new(&source, &indices, 8 << 20, 256 << 20, true).unwrap();
    let old_address = old.geometry(0..end, end..end).unwrap();
    let old_pages = old.finish(true).unwrap();
    let old_ms = started.elapsed().as_secs_f64() * 1000.0;
    let (pages, addresses, planning, packing) =
        replay(&source, &indices, &[(0..end, end..end)], 8 << 20, true);
    assert_eq!(addresses, [old_address]);
    compare(&pages, &old_pages);
    eprintln!(
        "同源250000三角分页CPU：old_ms={old_ms:.6} planning_ms={planning:.6} packing_ms={packing:.6} total_ms={:.6}；无Cook/PSO/GPU/RSS测量",
        planning + packing
    );
}
