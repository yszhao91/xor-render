//! 显式合法输入/边界guard，逐u32 wrapping；不要求任何越界Load返回零。
pub(super) const INPUT: [u32; 3] = [5, 3, 1];
pub(super) const OUTPUT: [u32; 3] = [7, 4, 1];
pub(super) const DISPATCH: [u32; 3] = [2, 4, 1];
pub(super) fn input_words() -> Vec<u32> {
    (0..INPUT[0] * INPUT[1])
        .flat_map(|i| {
            [
                u32::MAX - i,
                0x8000_0000 + i * 31,
                0x0102_0304 ^ i,
                0xffff_fff0u32.wrapping_add(i),
            ]
        })
        .collect()
}
pub(super) fn expected(source: &[u32]) -> Vec<u32> {
    let mut result = vec![super::super::fixture::GUARD; (OUTPUT[0] * OUTPUT[1] * 4) as usize];
    for y in 0..INPUT[1] {
        for x in 0..INPUT[0] {
            let from = ((y * INPUT[0] + x) * 4) as usize;
            let to = ((y * OUTPUT[0] + x) * 4) as usize;
            for (channel, add) in [3, 5, 7, 11].into_iter().enumerate() {
                result[to + channel] = source[from + channel].wrapping_add(add);
            }
        }
    }
    result
}
pub(super) fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|v| v.to_le_bytes()).collect()
}
