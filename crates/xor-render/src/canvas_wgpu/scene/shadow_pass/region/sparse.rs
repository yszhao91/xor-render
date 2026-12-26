//! 在完整风摆包围盒外保留旧深度。只在明显节省填充时才重放第二个不相交区域。
use super::Rect;

#[derive(Default)]
pub(super) struct Regions {
    all: Option<Rect>,
    strips: [[Option<Rect>; 2]; 2],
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
    pub(super) fn insert(&mut self, r: Rect, size: u32) {
        merge(&mut self.all, r);
        // 先外扩至纹素边界，再按半开区间切开。跨中线的遮挡物进入两边。
        let mid = size / 2;
        if r.x < mid {
            merge(
                &mut self.strips[0][0],
                Rect {
                    width: r.width.min(mid - r.x),
                    ..r
                },
            );
        }
        if r.x + r.width > mid {
            let x = r.x.max(mid);
            merge(
                &mut self.strips[0][1],
                Rect {
                    x,
                    width: r.x + r.width - x,
                    ..r
                },
            );
        }
        if r.y < mid {
            merge(
                &mut self.strips[1][0],
                Rect {
                    height: r.height.min(mid - r.y),
                    ..r
                },
            );
        }
        if r.y + r.height > mid {
            let y = r.y.max(mid);
            merge(
                &mut self.strips[1][1],
                Rect {
                    y,
                    height: r.y + r.height - y,
                    ..r
                },
            );
        }
    }
    pub(super) fn plan(self, size: u32) -> Option<[Option<Rect>; 2]> {
        let Some(full) = self.all else {
            return Some([None, None]);
        };
        let (mut best, mut cost) = ([Some(full), None], area(full));
        for pair in self.strips {
            let covered = pair.iter().flatten().copied().map(area).sum::<u64>();
            // 至少省掉半个包围矩形才允许额外提交。阈值只影响划分，不删除任一阴影纹素。
            if covered < cost && covered <= area(full) / 2 {
                best = pair;
                cost = covered;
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
                let mut regions = Regions::default();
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
