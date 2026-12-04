//! 同现材质PCG RXS-M-XS整数hash；负格点按bit模式，禁止饱和到0。
use super::*;
fn hash(value: u32) -> u32 {
    let state = value
        .wrapping_mul(HASH_STATE[0])
        .wrapping_add(HASH_STATE[1]);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(HASH_WORD);
    (word >> 22) ^ word
}
fn corner(cell: [i32; 2]) -> f32 {
    (hash((cell[0] as u32).wrapping_add(hash(cell[1] as u32))) >> 8) as f32 / 16_777_216.
}
pub(super) fn sample(point: [f32; 2]) -> XorResult<f32> {
    // 需留下一角点；f32可表示的有界端点确保CPU与WGSL i32转换同域。
    if point
        .iter()
        .any(|v| !v.is_finite() || !(-2147483520. ..=2147483520.).contains(v))
    {
        return Err(error("宏观噪声格点超出共同i32域，不能静默饱和"));
    }
    let cell = point.map(|v| v.floor() as i32);
    let f = point.map(|v| v - v.floor());
    let u = f.map(|v| v * v * (3. - 2. * v));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    Ok(mix(
        mix(corner(cell), corner([cell[0] + 1, cell[1]]), u[0]),
        mix(
            corner([cell[0], cell[1] + 1]),
            corner([cell[0] + 1, cell[1] + 1]),
            u[0],
        ),
        u[1],
    ))
}
