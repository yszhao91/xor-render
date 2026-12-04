//! 独立离散区间下界参考：不调用生产recipe、Shader函数或投影矩阵实现。

pub(super) fn base(bits: u32) -> u32 {
    // 用IEEE分类独立约束保守下界：负值/零/子正规/非有限/超过1均返回背景0。
    let exponent = (bits >> 23) & 255;
    if bits >> 31 != 0 || exponent == 0 || exponent == 255 || bits > 1.0_f32.to_bits() {
        0
    } else {
        bits
    }
}

pub(super) fn pyramid(depth: &[u32], extents: &[[u32; 2]]) -> Vec<Vec<u32>> {
    assert_eq!(depth.len(), (extents[0][0] * extents[0][1]) as usize);
    let mut levels = vec![depth.iter().copied().map(base).collect::<Vec<_>>()];
    for pair in extents.windows(2) {
        levels.push(reduce(levels.last().unwrap(), pair[0], pair[1]));
    }
    levels
}

fn reduce(source: &[u32], [sw, sh]: [u32; 2], [tw, th]: [u32; 2]) -> Vec<u32> {
    assert_eq!([tw, th], [(sw / 2).max(1), (sh / 2).max(1)]);
    // 数学footprint为半开区间：奇数轴延长一个child，相邻输出重叠；单轴不重复取样。
    let interval = |p: u32, size: u32| {
        let begin = (p * 2).min(size - 1);
        begin..(begin + 2 + size % 2).min(size)
    };
    let mut target = Vec::with_capacity((tw * th) as usize);
    for y in 0..th {
        for x in 0..tw {
            let mut minimum = 1.0_f64;
            for cy in interval(y, sh) {
                for cx in interval(x, sw) {
                    minimum =
                        minimum.min(f64::from(f32::from_bits(source[(cy * sw + cx) as usize])));
                }
            }
            target.push((minimum as f32).to_bits());
        }
    }
    target
}

#[test]
fn reverse_z_hzb_min_golden_preserves_npot_edges_and_zero_lower_bounds() {
    let input = [0.875_f32, 0.75, 0.625, 0.5, 0.375, 0.25, 0.125];
    let bits: Vec<_> = input.into_iter().map(f32::to_bits).collect();
    let expected: Vec<_> = [0.625_f32, 0.375, 0.125]
        .into_iter()
        .map(f32::to_bits)
        .collect();
    for (first, middle) in [([7, 1], [3, 1]), ([1, 7], [1, 3])] {
        let actual = pyramid(&bits, &[first, middle, [1, 1]]);
        assert_eq!(actual[1], expected, "最后child不能被floor尺寸丢掉");
        assert_eq!(actual[2], [0.125_f32.to_bits()]);
    }
    // 5×3的两窗口为columns0..3/2..5，均完整覆盖rows0..3；手写末行/列golden。
    let mut grid = vec![0.75_f32.to_bits(); 15];
    grid[10] = 0.25_f32.to_bits();
    grid[14] = 0;
    let result = pyramid(&grid, &[[5, 3], [2, 1], [1, 1]]);
    assert_eq!(result[1], [0.25_f32.to_bits(), 0]);
    assert_eq!(result[2], [0]);
    assert_eq!(
        base(f32::MIN_POSITIVE.to_bits()),
        f32::MIN_POSITIVE.to_bits()
    );
    assert_eq!(base(1.0_f32.to_bits()), 1.0_f32.to_bits());
    for bits in [
        0,
        1,
        0x007f_ffff,
        (-0.0_f32).to_bits(),
        (-0.5_f32).to_bits(),
        1.25_f32.to_bits(),
        f32::NAN.to_bits(),
        f32::INFINITY.to_bits(),
    ] {
        assert_eq!(base(bits), 0, "FTZ/异常值不得造出正遮挡下界");
    }
    assert_eq!(pyramid(&[0], &[[1, 1]]), [vec![0]]);
}
