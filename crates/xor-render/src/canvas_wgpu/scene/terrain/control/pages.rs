//! 控制图分页以完整纹素行为单位，保留跨页双线性足迹。只在同名同布局的新版本到达时比较。
//! 一页八行是传输粒度，合并相邻区间，不改变纹理尺寸、精度或常驻上限。
use super::ControlTextureOwner;
use std::{ops::Range, sync::Arc};

pub(super) struct Pages {
    pub previous: Option<Arc<ControlTextureOwner>>,
    pub spans: Vec<(Range<u32>, bool)>,
}
impl Pages {
    pub fn plan(previous: Option<Arc<ControlTextureOwner>>, data: &[u8], size: [u32; 2]) -> Self {
        let spans = match &previous {
            Some(old) => regions(old.source.rgba(), data, size),
            None => vec![(0..size[1], true)],
        };
        let previous = previous.filter(|_| spans.iter().any(|(_, dirty)| !*dirty));
        Self { previous, spans }
    }
    pub fn dirty_rows(&self) -> u32 {
        self.spans
            .iter()
            .filter(|(_, dirty)| *dirty)
            .map(|(r, _)| r.end - r.start)
            .sum()
    }
}
fn regions(old: &[u8], new: &[u8], [width, height]: [u32; 2]) -> Vec<(Range<u32>, bool)> {
    let stride = width as usize * 4;
    let mut spans: Vec<(Range<u32>, bool)> = Vec::new();
    for start in (0..height).step_by(8) {
        let end = (start + 8).min(height);
        let bytes = start as usize * stride..end as usize * stride;
        let dirty = old[bytes.clone()] != new[bytes];
        if let Some((rows, _)) = spans.last_mut().filter(|(_, last)| *last == dirty) {
            rows.end = end;
        } else {
            spans.push((start..end, dirty));
        }
    }
    spans
}

#[test]
fn only_changed_pages_stage_and_tail_is_exact() {
    let old = vec![0; 13 * 4 * 35];
    let mut new = old.clone();
    assert_eq!(regions(&old, &new, [13, 35]), vec![(0..35, false)]);
    new[13 * 4 * 8] = 1;
    new[13 * 4 * 16] = 1;
    *new.last_mut().unwrap() = 3;
    let spans = regions(&old, &new, [13, 35]);
    assert_eq!(
        spans,
        vec![
            (0..8, false),
            (8..24, true),
            (24..32, false),
            (32..35, true)
        ]
    );
    let mut rebuilt = Vec::new();
    for (r, dirty) in spans {
        let data = if dirty { &new } else { &old };
        rebuilt.extend_from_slice(&data[r.start as usize * 52..r.end as usize * 52]);
    }
    assert_eq!(rebuilt, new);
}
