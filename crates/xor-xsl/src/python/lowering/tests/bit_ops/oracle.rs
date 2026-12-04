//! 独立Rust位循环oracle；不调生产算法/Naga builtin或复制驱动期望表。
pub(super) const NAMES: [&str; 8] = [
    "countLeadingZeros",
    "countTrailingZeros",
    "countOneBits",
    "reverseBits",
    "firstLeadingBit",
    "firstTrailingBit",
    "extractBits",
    "insertBits",
];
/// 每条[v, offset, count, newbits]；包含动态>32域，不能把这些都当常量正控。
pub(super) const INPUT: [[u32; 4]; 8] = [
    [0, 0, 0, u32::MAX],
    [u32::MAX, 0, 32, 0],
    [0x8000_0000, 31, 8, 3],
    [0x7fff_ffff, 32, 1, u32::MAX],
    [0x0102_0304, 3, 9, 0xa5a5_a5a5],
    [0xaaaa_aaaa, 33, 33, 0x5555_5555],
    [1, u32::MAX, u32::MAX, u32::MAX],
    [0x8000_0001, 12, 16, 0x8000_0000],
];
pub(super) fn row(value: u32, newbits: u32, offset: u32, count: u32, signed: bool) -> [u32; 8] {
    let bits: [bool; 32] = std::array::from_fn(|i| value & (1u32 << i) != 0);
    let replacement: [bool; 32] = std::array::from_fn(|i| newbits & (1u32 << i) != 0);
    let leading = bits.iter().rev().take_while(|&&v| !v).count() as u32;
    let trailing = bits.iter().take_while(|&&v| !v).count() as u32;
    let ones = bits.iter().filter(|&&v| v).count() as u32;
    let reversed = bits
        .iter()
        .enumerate()
        .fold(0u32, |out, (i, &bit)| out | (u32::from(bit) << (31 - i)));
    let significant = (0..32).rev().find(|&i| bits[i] != (signed && bits[31]));
    let first_leading = significant.map_or(u32::MAX, |i| i as u32);
    let first_trailing = bits.iter().position(|&v| v).map_or(u32::MAX, |i| i as u32);
    let start = offset.min(32) as usize;
    let count = count.min(32 - start as u32) as usize;
    let sign = signed && count > 0 && bits[start + count - 1];
    let mut extracted = [sign; 32];
    extracted[..count].copy_from_slice(&bits[start..start + count]);
    let mut inserted = bits;
    inserted[start..start + count].copy_from_slice(&replacement[..count]);
    let encode = |array: [bool; 32]| {
        array
            .iter()
            .enumerate()
            .fold(0u32, |out, (i, &b)| out | (u32::from(b) << i))
    };
    [
        leading,
        trailing,
        ones,
        reversed,
        first_leading,
        first_trailing,
        encode(extracted),
        encode(inserted),
    ]
}
/// 与真实kernel一致：scalar/vec2/vec3/vec4，各unsigned后signed，每operation逐component。
pub(super) fn expected() -> Vec<u32> {
    let mut out = Vec::new();
    for [value, offset, count, newbits] in INPUT {
        let components = [value, newbits, !value, !newbits];
        let replacement = [newbits, value, !newbits, !value];
        for width in 1..=4 {
            for signed in [false, true] {
                for operation in 0..8 {
                    for (&value, &replacement) in components.iter().zip(&replacement).take(width) {
                        out.push(row(value, replacement, offset, count, signed)[operation]);
                    }
                }
            }
        }
    }
    out
}
#[test]
fn independent_oracle_known_zero_sign_extension_and_reversal_edges() {
    assert_eq!(
        row(0, 0, 0, 0, false),
        [32, 32, 0, 0, u32::MAX, u32::MAX, 0, 0]
    );
    assert_eq!(
        row(u32::MAX, 0, 0, 32, false),
        [0, 0, 32, u32::MAX, 31, 0, u32::MAX, 0]
    );
    assert_eq!(
        row(u32::MAX, 0, 0, 32, true),
        [0, 0, 32, u32::MAX, u32::MAX, 0, u32::MAX, 0]
    );
    assert_eq!(
        row(0x8000_0000, 1, 31, 1, true),
        [0, 31, 1, 1, 30, 31, u32::MAX, 0x8000_0000]
    );
    assert_eq!(row(1, 0, u32::MAX, u32::MAX, false)[6..], [0, 1]);
    assert_eq!(expected().len(), 8 * 160);
}
#[test]
#[ignore = "Root纯CPU导出独立数学输入/expected，不是GPU完成"]
fn export_independent_bits_dataset_for_normal_compute_product() {
    use std::io::Write;
    let path = std::env::var_os("XOR_XSL_BIT_ORACLE").expect("需指定新oracle输出文件");
    let data=serde_json::to_vec_pretty(&serde_json::json!({
        "schema":"XOR_BITS_32_ORACLE_V1","records":INPUT,"input_words":INPUT.concat(),
        "words_per_record":160,"expected_words":expected(),"backend_expected_source":"独立Rust bool位循环，不读GPU/Naga结果",
    })).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap()
        .write_all(&data)
        .unwrap();
}
