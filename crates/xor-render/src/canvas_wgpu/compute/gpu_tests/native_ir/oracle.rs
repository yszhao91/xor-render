//! 独立dyadic数值表；weak CAS允许两种合法结果，但不允许任意输出。
pub(super) const WORDS: usize = 39;
pub(super) fn expected(unsigned_exchanged: bool, signed_exchanged: bool) -> Vec<u32> {
    let mut result = vec![
        5,
        u32::from(unsigned_exchanged),
        if unsigned_exchanged { 7 } else { 5 },
        15,
        u32::from(!unsigned_exchanged),
        (-3i32) as u32,
        u32::from(signed_exchanged),
        if signed_exchanged { 9 } else { (-3i32) as u32 },
        (-7i32) as u32,
        u32::from(!signed_exchanged),
    ];
    result.extend([0.75f32, -1., 2., -4., 1.5, -1.375].map(f32::to_bits));
    result.extend([4, 1]);
    result.extend([0.25f32, -1., 1., 4.].map(f32::to_bits));
    result.extend([3, 6]);
    result.extend([-0.375f32, 0.34375].map(f32::to_bits));
    result.extend([
        30,
        u32::from(unsigned_exchanged),
        16,
        32,
        u32::from(unsigned_exchanged),
        u32::from(!unsigned_exchanged),
    ]);
    result.extend([1f32, 2., -0.5].map(f32::to_bits));
    result.push(4);
    // 独立布局/数值oracle：a在byte0，b在byte16，二者及和均为精确二进制小数。
    result.extend([1.5f32, -2.75, -1.25].map(f32::to_bits));
    assert_eq!(result.len(), WORDS);
    result
}
