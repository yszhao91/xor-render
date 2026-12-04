//! 独立人工定义：常量Depth层暗/亮为0/1，半段过渡与淡出取可精确二进制值。
pub(super) const DEPTHS: [f32; 18] = [
    0.0, 1.0, 7.0, 8.0, 9.0, 10.0, 11.0, 18.0, 19.0, 20.0, 21.0, 28.0, 29.0, 30.0, 31.0, 35.0,
    40.0, 41.0,
];
pub(super) fn expected(cascades: u32, variant: &str) -> Vec<u32> {
    let mut expected: [f32; 18] = if cascades == 2 {
        [
            1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
            1.0,
        ]
    } else {
        [
            1.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.5, 1.0,
            1.0,
        ]
    };
    match variant {
        "baseline" => {}
        "receiver-bias" => expected[1] = 1.0,
        "normal-bias" | "outside" => expected.fill(1.0),
        _ => panic!("未冻结的受控case"),
    }
    expected.into_iter().map(f32::to_bits).collect()
}
