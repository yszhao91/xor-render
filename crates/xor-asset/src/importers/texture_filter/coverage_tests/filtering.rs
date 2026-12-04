use super::*;

#[test]
fn coverage_recovers_nonzero_mask_area_when_every_independent_tail_texel_is_below_cutoff() {
    let mut pixels = vec![[0, 0, 255, 0]; 16];
    for i in [0, 1, 4, 2] {
        pixels[i] = [255, 0, 0, 128];
    }
    // 原图4/16通过.5，但两生成块仅96/32，其余为0，旧层全部被裁剪。
    let old = filtered(
        [4, 4],
        &pixels,
        Recipe::Color {
            alpha: Alpha::Independent,
        },
        0,
    );
    assert_eq!(
        old.mips[1]
            .rgba8
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .max(),
        Some(96)
    );
    assert_eq!(passing(&old.mips[1].rgba8, 0.5, 1.0), 0);
    let covered = filtered([4, 4], &pixels, recipe(0.5, 1.0), 0);
    assert_eq!(passing(&covered.mips[1].rgba8, 0.5, 1.0), 1);
    assert_eq!(&covered.mips[1].rgba8[..3], &[255, 0, 0]);
    assert_eq!(covered.mip_provenance.unwrap().recipe(), recipe(0.5, 1.0));
}

#[test]
fn coverage_preserves_sparse_tail_area_and_straight_rgb_without_feeding_adjusted_mips() {
    // 四个2×2块各有4/2/1/0个红色有效texel；透明蓝色不可污染红色边缘。
    let mut pixels = vec![[0, 0, 255, 0]; 16];
    for i in [0, 1, 4, 5, 2, 3, 8] {
        pixels[i] = [255, 0, 0, 255];
    }
    let payload = filtered([4, 4], &pixels, recipe(0.75, 1.0), 0);
    assert_eq!(
        payload.mips[0].rgba8.as_ref(),
        pixels.iter().flatten().copied().collect::<Vec<_>>()
    );
    // 源7/16，该级目标1.75/4；可达0/1/2/3，最近2/4。
    assert_eq!(passing(&payload.mips[1].rgba8, 0.75, 1.0), 2);
    for rgba in payload.mips[1].rgba8.as_chunks::<4>().0 {
        if rgba[3] != 0 {
            assert_eq!(&rgba[..3], &[255, 0, 0]);
        }
    }
    // 1×1只能0或1；7/16<1/2，最接近为0。重采已校正层可能改变此结果。
    assert_eq!(passing(&payload.mips[2].rgba8, 0.75, 1.0), 0);
    assert_eq!(&payload.mips[2].rgba8[..3], &[255, 0, 0]);
    let again = filtered([4, 4], &pixels, recipe(0.75, 1.0), 0);
    assert_eq!(payload, again);
}

#[test]
fn coverage_uses_original_source_for_npot_resize_and_exact_nearest_reachable_group_area() {
    let pixels = [255, 0, 255, 0, 0].map(|a| [255, 0, 0, a]);
    let payload = filtered([5, 1], &pixels, recipe(0.5, 1.0), 2);
    // 独立区间重叠：5→2得到原alpha [.6,.2]，源2/5，目标0.8/2。
    // 最接近可达1/2；完整链仍沿原图2/5目标。
    assert_eq!(passing(&payload.mips[0].rgba8, 0.5, 1.0), 1);
    assert_eq!(passing(&payload.mips[1].rgba8, 0.5, 1.0), 0);
    for rgba in payload.mips[0].rgba8.as_chunks::<4>().0 {
        assert_eq!(&rgba[..3], &[255, 0, 0]);
    }

    // 独立7→3区间积分为[6/7,3/7,3/7]；中级1/3通过，原图4/7通过。
    // 最后一级必须按原图4/7选择1，不能把中级1/3当新目标而选择0。
    let resized = filtered(
        [7, 1],
        &[255, 255, 0, 255, 0, 255, 0].map(|a| [255, 0, 0, a]),
        recipe(0.5, 1.0),
        3,
    );
    assert_eq!(passing(&resized.mips[0].rgba8, 0.5, 1.0), 1);
    assert_eq!(passing(&resized.mips[1].rgba8, 0.5, 1.0), 1);

    // 两个生成texel原alpha同为.25，统一scale只能同时通过；1/4更接近0/2而不是2/2。
    let tied = filtered(
        [4, 2],
        &[
            [255, 0, 0, 255],
            [0, 0, 255, 0],
            [255, 0, 0, 255],
            [0, 0, 255, 0],
            [0, 0, 255, 0],
            [0, 0, 255, 0],
            [0, 0, 255, 0],
            [0, 0, 255, 0],
        ],
        recipe(0.5, 1.0),
        0,
    );
    assert_eq!(passing(&tied.mips[1].rgba8, 0.5, 1.0), 0);
}

#[test]
fn coverage_handles_zero_cutoff_factor_and_unreachable_mask_without_changing_material_threshold() {
    let pixels = [
        [255, 0, 0, 255],
        [0, 0, 255, 0],
        [255, 0, 0, 255],
        [0, 0, 255, 0],
    ];
    for (cutoff, factor, expected) in [(0.0, 0.0, 1), (0.5, 0.0, 0), (1.25, 1.0, 0), (0.75, 0.5, 0)]
    {
        let value = filtered([2, 2], &pixels, recipe(cutoff, factor), 0);
        assert_eq!(passing(&value.mips[1].rgba8, cutoff, factor), expected);
        assert_eq!(
            value.mip_provenance.unwrap().recipe(),
            recipe(cutoff, factor)
        );
    }
    let zeros = filtered([2, 2], &[[255, 0, 0, 0]; 4], recipe(0.5, 1.0), 0);
    assert_eq!(zeros.mips[1].rgba8.as_ref(), &[0; 4]);
    // 相等阈值原f32乘法，不用量化后的effectiveCutoff近似。
    assert_eq!(
        Alpha::cutoff_coverage(0.5, 0.5)
            .unwrap()
            .coverage_threshold()
            .unwrap(),
        Some(255)
    );
    assert_eq!(
        Alpha::cutoff_coverage(0.5, 1.0)
            .unwrap()
            .coverage_threshold()
            .unwrap(),
        Some(128)
    );
}
