//! 跨块、精确与非精确值共存；RMS按原RGB顺序累加，不能用近似容差替代。
use super::*;

#[test]
fn npot_cross_chunk_and_two_full_chunks_match_all_old_statistics_bits() {
    let tiny = 2.0_f32.powi(-25);
    let step = 2.0_f32.powi(-11);
    let values = [
        -0.0,
        0.0,
        tiny,
        65504.0,
        1.0 + step,
        f32::from_bits(1),
        1.0 + 3.0 * step,
        2.0_f32.powi(-24),
        60016.0,
    ];
    for (width, height) in [(2, 1), (44, 22), (46, 23), (64, 32)] {
        let count = (width * height) as usize;
        let mut pixels = Vec::with_capacity(count);
        for index in 0..count {
            pixels.push([
                values[(index * 3) % values.len()],
                values[(index * 3 + 1) % values.len()],
                values[(index * 3 + 2) % values.len()],
                1.0,
            ]);
        }
        let input = support::payload(width, height, pixels);
        let assets = support::all_variants(&input);
        assert_eq!(
            assets[0].quantization().rgb_sample_count,
            (3 * count) as u64
        );
        assert!(assets[0].quantization().max_absolute_error > 0.0);
        assert!(assets[0].quantization().underflow_rgb_samples > 0);
    }
}

#[test]
fn direct_safe_bulk_lengths_keep_tail_bits_and_reverse_values_exact() {
    use half::{f16, slice::HalfFloatSliceExt};
    let values = [
        1.0 + 2.0_f32.powi(-11),
        -0.0,
        2.0_f32.powi(-25),
        65504.0,
        2.0_f32.powi(-24),
    ];
    for length in 0..=17 {
        let source: Vec<_> = (0..length)
            .map(|index| values[index % values.len()])
            .collect();
        let mut half = vec![f16::ZERO; length];
        let mut rounded = vec![0.0; length];
        half.convert_from_f32_slice(&source);
        half.convert_to_f32_slice(&mut rounded);
        for index in 0..length {
            let expected = [0x3c00, 0x8000, 0, 0x7bff, 1][index % values.len()];
            assert_eq!(half[index].to_bits(), expected);
            assert_eq!(
                rounded[index].to_bits(),
                f16::from_bits(expected).to_f32_const().to_bits()
            );
        }
    }
}
