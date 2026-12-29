//! 在完整风摆包围盒外保留旧深度。只在明显节省填充时才重放第二个不相交区域。
use super::Rect;

#[derive(Default)]
pub(super) struct Regions {
    all: Option<Rect>,
    adaptive: bool,
    strips: [[Option<Rect>; 8]; 2],
}
fn merge(target: &mut Option<Rect>, r: Rect) {
    *target = Some(match *target {
        None => r,
        Some(old) => {
            let x = r.x.min(old.x);
            let y = r.y.min(old.y);
            Rect {
                x,
                y,
                width: (r.x + r.width).max(old.x + old.width) - x,
                height: (r.y + r.height).max(old.y + old.height) - y,
            }
        }
    });
}
fn area(r: Rect) -> u64 {
    u64::from(r.width) * u64::from(r.height)
}
impl Regions {
    pub(super) fn new(adaptive: bool) -> Self {
        Self {
            adaptive,
            ..Self::default()
        }
    }
    pub(super) fn insert(&mut self, r: Rect, size: u32) {
        merge(&mut self.all, r);
        // 沿每个方向裁切原包围盒。边界只取一次整除，奇数分辨率和跨条带对象也无缝。
        let count = if self.adaptive { 8 } else { 2 };
        for (axis, strips) in self.strips.iter_mut().enumerate() {
            let (a, b) = if axis == 0 {
                (r.x, r.x + r.width)
            } else {
                (r.y, r.y + r.height)
            };
            for (i, slot) in strips.iter_mut().take(count as usize).enumerate() {
                let lo = a.max(size * i as u32 / count);
                let hi = b.min(size * (i as u32 + 1) / count);
                if lo >= hi {
                    continue;
                }
                merge(
                    slot,
                    if axis == 0 {
                        Rect {
                            x: lo,
                            width: hi - lo,
                            ..r
                        }
                    } else {
                        Rect {
                            y: lo,
                            height: hi - lo,
                            ..r
                        }
                    },
                );
            }
        }
    }
    pub(super) fn plan(self, size: u32) -> Option<[Option<Rect>; 2]> {
        let Some(full) = self.all else {
            return Some([None, None]);
        };
        let (mut best, mut cost) = ([Some(full), None], area(full));
        // 前后缀合并给出两个不重叠的保守重放域。提交上限仍是两次。
        let count = if self.adaptive { 8 } else { 2 };
        for strips in self.strips {
            let mut right = strips;
            for i in (1..count - 1).rev() {
                if let Some(r) = right[i + 1] {
                    merge(&mut right[i], r);
                }
            }
            let mut left = None;
            for i in 0..count - 1 {
                if let Some(r) = strips[i] {
                    merge(&mut left, r);
                }
                let pair = [left, right[i + 1]];
                let covered = pair.into_iter().flatten().map(area).sum::<u64>();
                if covered < cost && covered <= area(full) / 2 {
                    best = pair;
                    cost = covered;
                }
            }
        }
        (cost < u64::from(size).pow(2)).then_some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conservative_half_open_strips_cover_every_original_texel_once() {
        for size in [7, 8, 31] {
            for x in 0..size {
                let mut regions = Regions::new(true);
                let boxes = [
                    Rect {
                        x: 0,
                        y: 0,
                        width: 1,
                        height: 1,
                    },
                    Rect {
                        x: size - 1,
                        y: size - 1,
                        width: 1,
                        height: 1,
                    },
                    Rect {
                        x,
                        y: size / 2,
                        width: 3.min(size - x),
                        height: 1,
                    },
                ];
                for r in boxes {
                    regions.insert(r, size);
                }
                if let Some(plan) = regions.plan(size) {
                    for b in boxes {
                        for i in b.x..b.x + b.width {
                            let hits = plan
                                .iter()
                                .flatten()
                                .filter(|r| {
                                    i >= r.x
                                        && i < r.x + r.width
                                        && b.y >= r.y
                                        && b.y < r.y + r.height
                                })
                                .count();
                            assert_eq!(hits, 1);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn two_clusters_in_one_quadrant_do_not_flush_the_gap() {
        let mut baseline = Regions::default();
        let mut candidate = Regions::new(true);
        for x in [1, 13] {
            let r = Rect {
                x,
                y: x,
                width: 2,
                height: 2,
            };
            baseline.insert(r, 32);
            candidate.insert(r, 32);
        }
        let cost = |r: Regions| {
            r.plan(32)
                .unwrap()
                .into_iter()
                .flatten()
                .map(area)
                .sum::<u64>()
        };
        assert_eq!(cost(baseline), 196);
        assert_eq!(cost(candidate), 8);
    }
    #[test]
    fn sparse_corners_and_dense_canopy_have_distinct_plans() {
        let mut r = Regions::default();
        r.insert(
            Rect {
                x: 1,
                y: 0,
                width: 2,
                height: 2,
            },
            16,
        );
        r.insert(
            Rect {
                x: 12,
                y: 12,
                width: 2,
                height: 3,
            },
            16,
        );
        assert_eq!(
            r.plan(16)
                .unwrap()
                .into_iter()
                .flatten()
                .map(area)
                .sum::<u64>(),
            10
        );
        let mut r = Regions::default();
        r.insert(
            Rect {
                x: 0,
                y: 0,
                width: 16,
                height: 16,
            },
            16,
        );
        assert!(r.plan(16).is_none());
        assert_eq!(Regions::default().plan(16), Some([None, None]));
    }
}
