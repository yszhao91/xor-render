//! 手定纹素与屏幕坐标的独立dyadic oracle；不执行Shader/IR计算参考值。
pub(super) const WIDTH: u32 = 8;
pub(super) const HEIGHT: u32 = 6;
pub(super) const TWO_D: [u8; 16] = [
    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
];

pub(super) fn volume() -> Vec<u8> {
    // 深度3的z=.5恰在中间层中心，避免nearest在两层之间的舍入歧义。
    [[0, 0, 0, 0], [0, 255, 0, 255], [255, 0, 255, 255]]
        .into_iter()
        .flat_map(|color| color.repeat(4))
        .collect()
}
pub(super) fn expected_bits() -> Vec<u32> {
    let colors = [
        [1.0f32, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        [1.0, 1.0, 1.0, 1.0],
    ];
    let volume_middle = [0.0f32, 1.0, 0.0, 1.0];
    let mut result = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            // Viewport原点在左上；作者UV由NDC正Y生成，恰与图像Y相反。
            let source_x = (2 * x + 1) / WIDTH;
            let source_y = 1 - (2 * y + 1) / HEIGHT;
            let color = colors[(source_y * 2 + source_x) as usize];
            result.extend(
                color
                    .into_iter()
                    .zip(volume_middle)
                    .map(|(a, b)| (a * 0.5 + b * 0.5).to_bits()),
            );
        }
    }
    result
}
