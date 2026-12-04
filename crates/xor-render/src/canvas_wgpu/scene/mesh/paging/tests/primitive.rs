//! 独立集合式Oracle对照一次查询票据；全部顶点字节、绕序、页边界与实际费用保真。
use super::super::{layout::GeometryPageLayout, remap::PageBuilder};
use super::*;
use std::collections::{HashMap, HashSet};
#[derive(Default)]
struct Reference {
    vertices: Vec<SceneVertex>,
    indices: Vec<u32>,
    map: HashMap<u32, u32>,
    sources: Vec<u32>,
}
impl Reference {
    fn additional(&self, p: &[u32]) -> usize {
        p.iter()
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .filter(|v| !self.map.contains_key(v))
            .count()
    }
    fn append(&mut self, p: &[u32], source: &[SceneVertex]) {
        for &index in p {
            let local = *self.map.entry(index).or_insert_with(|| {
                let local = self.vertices.len() as u32;
                self.vertices.push(source[index as usize]);
                self.sources.push(index);
                local
            });
            self.indices.push(local);
        }
    }
    fn compare(&self, page: super::super::GeometryCpuPage, track: bool) {
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&self.vertices),
            bytemuck::cast_slice::<_, u8>(&page.vertices)
        );
        assert_eq!(self.indices, page.indices);
        if track {
            assert_eq!(
                page.source_vertices.as_deref(),
                Some(self.sources.as_slice())
            );
        } else {
            assert!(page.source_vertices.is_none());
        }
    }
}
#[test]
fn paging_primitive_ticket_matches_independent_remap_page_edges_bits_and_actual_fees() {
    let source = vertices(64);
    let layout = GeometryPageLayout::new(5 * 72).unwrap();
    for track in [false, true] {
        let mut page = PageBuilder::with_sources(track, source.len(), u64::MAX).unwrap();
        let mut old = Reference::default();
        let mut total = 0u64;
        let mut expected_total = 0u64;
        let mut flushes = 0;
        for n in 0..600u32 {
            let i = n % 60;
            let p = if n % 3 == 0 {
                vec![i, i, i + 1]
            } else if n % 3 == 1 {
                vec![i + 2, i, i + 3]
            } else {
                vec![i, i + 1]
            };
            let mut added = old.additional(&p);
            let expected_fit = old.vertices.len() + added <= layout.vertices
                && old.indices.len() + p.len() <= layout.indices;
            let prepared = page.prepare_primitive(&p).unwrap();
            assert_eq!(prepared.fits(&layout), expected_fit);
            let prepared = if expected_fit {
                prepared
            } else {
                let _released_prepared = prepared;
                old.compare(page.finish(), track);
                flushes += 1;
                page = PageBuilder::with_sources(track, source.len(), u64::MAX).unwrap();
                old = Reference::default();
                added = old.additional(&p);
                page.prepare_primitive(&p).unwrap()
            };
            assert!(prepared.fits(&layout));
            let expected = added as u64 * (72 + u64::from(track) * 4) + p.len() as u64 * 4;
            assert_eq!(prepared.additional_bytes(), expected);
            assert_eq!(prepared.additional_bytes(), expected);
            total += prepared.additional_bytes();
            expected_total += expected;
            prepared.append(&source).unwrap();
            old.append(&p, &source);
        }
        old.compare(page.finish(), track);
        assert!(flushes > 100);
        assert_eq!(total, expected_total);
    }
}
#[test]
fn paging_primitive_ticket_invalid_source_never_installs_partial_vertex_or_index_rows() {
    let source = vertices(3);
    let mut page = PageBuilder::with_sources(true, source.len(), u64::MAX).unwrap();
    page.prepare_primitive(&[0, 1, 2])
        .unwrap()
        .append(&source)
        .unwrap();
    assert!(page.prepare_primitive(&[2, 3, 1]).is_err());
    let actual = page.finish();
    assert_eq!(actual.indices, [0, 1, 2]);
    assert_eq!(actual.vertices, source);
    assert_eq!(actual.source_vertices.as_deref(), Some(&[0, 1, 2][..]));
    let mut page = PageBuilder::with_sources(false, 0, 0).unwrap();
    assert!(page.prepare_primitive(&[0]).is_err());
}
