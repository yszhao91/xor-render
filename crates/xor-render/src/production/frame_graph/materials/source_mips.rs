//! 采样尾追加的整数源域合同；不能把尺寸/层数当作f32矩阵。
pub(super) fn valid(words: &[u32]) -> bool {
    words.len().is_multiple_of(4)
        && words.as_chunks::<4>().0.iter().all(|s| {
            s[0] > 0
                && s[1] > 0
                && s[2] > 0
                && s[2] <= u32::BITS - s[0].max(s[1]).leading_zeros()
                && s[3] < s[2]
        })
}
