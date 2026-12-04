//! 原 PNG 编码路径的尾块准入，不能在编码器 Drop 吞错后发布部分 atlas。
use super::super::png_output::encode;

#[test]
fn v2_atlas_png_exact_tail_capacity_preserves_bytes_and_rejects_every_partial_iend() {
    let image = image::RgbaImage::from_raw(
        2,
        2,
        vec![1, 2, 3, 0, 4, 5, 6, 128, 7, 8, 9, 255, 10, 11, 12, 64],
    )
    .unwrap();
    let expected = encode(image.clone(), 1 << 20).unwrap();
    let exact = expected.len() as u64;
    assert!(expected.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82,]));
    let admitted = encode(image.clone(), exact).unwrap();
    assert_eq!(admitted, expected);
    assert_eq!(
        image::load_from_memory(&admitted).unwrap().into_rgba8(),
        image
    );
    for missing in 1..=12 {
        assert!(
            encode(image.clone(), exact - missing).is_err(),
            "IEND 缺 {missing}B 必须拒绝，不能发布部分 atlas"
        );
    }
}
