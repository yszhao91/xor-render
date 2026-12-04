//! 与R54原HashMap分页实现比较全部输出，不以计时或近似拓扑替代正确性。
use super::super::packing::GeometryPacker;
use super::oracle;
use super::*;
use oracle::GeometryPacker as OldPacker;

fn compare_pages(actual: &[GeometryCpuPage], expected: &[GeometryCpuPage]) {
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&a.vertices),
            bytemuck::cast_slice::<_, u8>(&b.vertices)
        );
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.source_vertices, b.source_vertices);
    }
}
#[test]
fn dense_paging_matches_original_hash_oracle_pages_addresses_repeats_degenerate_and_empty() {
    let source = vertices(71);
    let mut state = 31231u32;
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
    for bytes in [216, 360, 1024, 1 << 20] {
        for track in [false, true] {
            let mut old = OldPacker::new(&source, &indices, bytes, u64::MAX, track).unwrap();
            let mut new = GeometryPacker::new(&source, &indices, bytes, u64::MAX, track).unwrap();
            for (tri, edge) in [
                (0..300, edges..end),
                (300..6300, end..end),
                (end..end, end..end),
                (0..300, edges..end),
            ] {
                assert_eq!(
                    new.geometry(tri.clone(), edge.clone()).unwrap(),
                    old.geometry(tri, edge).unwrap()
                );
            }
            compare_pages(&new.finish(true).unwrap(), &old.finish(true).unwrap());
        }
    }
    let mut old = OldPacker::new(&source, &[0, 1, 71], 216, u64::MAX, false).unwrap();
    let mut new = GeometryPacker::new(&source, &[0, 1, 71], 216, u64::MAX, false).unwrap();
    assert!(old.geometry(0..3, 3..3).is_err());
    assert!(new.geometry(0..3, 3..3).is_err());
    assert!(GeometryPacker::new(&source, &[], 216, 71 * 12 - 1, false).is_err());
}

#[test]
fn actual_250000_triangle_original_and_dense_paging_same_input_timing_keeps_every_byte() {
    let triangles = 250_000u32;
    let source = vertices(triangles + 2);
    let indices = (0..triangles)
        .flat_map(|i| [i, i + 1, i + 2])
        .collect::<Vec<_>>();
    let end = indices.len() as u32;
    let started = web_time::Instant::now();
    let mut old = OldPacker::new(&source, &indices, 8 << 20, 256 << 20, true).unwrap();
    let old_addresses = old.geometry(0..end, end..end).unwrap();
    let old_pages = old.finish(true).unwrap();
    let old_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = web_time::Instant::now();
    let mut new = GeometryPacker::new(&source, &indices, 8 << 20, 256 << 20, true).unwrap();
    let new_addresses = new.geometry(0..end, end..end).unwrap();
    let new_pages = new.finish(true).unwrap();
    let new_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(new_addresses, old_addresses);
    compare_pages(&new_pages, &old_pages);
    eprintln!(
        "真实同输入分页CPU：triangles={triangles} source_vertices={} page_bytes={} old_ms={old_ms:.6} dense_ms={new_ms:.6} pages={} scratch_bytes={}；不包含Cook/PSO/GPU/RSS",
        source.len(),
        8 << 20,
        new_pages.len(),
        source.len() * 12
    );
}
