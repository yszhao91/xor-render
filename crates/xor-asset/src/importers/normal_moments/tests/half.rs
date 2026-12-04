#[test]
fn binary16_rounding_endpoints_ties_and_all_finite_unit_values() {
    use super::super::half::{decode, encode};
    for (value, bits) in [
        (0.0, 0),
        (1.0, 0x3c00),
        (-1.0, 0xbc00),
        (0.5, 0x3800),
        (2.0f64.powi(-24), 1),
        (2.0f64.powi(-25), 0),
        (3.0 * 2.0f64.powi(-25), 2),
        (1.0 / 16384.0, 0x0400),
        (0.5 + 2.0f64.powi(-12), 0x3800),
        (0.5 + 3.0 * 2.0f64.powi(-12), 0x3802),
    ] {
        assert_eq!(encode(value).unwrap(), bits, "独立IEEE黄金{value}");
    }
    assert_eq!(encode(-0.0).unwrap(), 0x8000);
    for bits in 0u16..=0x3c00 {
        let value = decode(bits).unwrap();
        assert_eq!(encode(value).unwrap(), bits);
        assert_eq!(encode(-value).unwrap(), bits | 0x8000);
    }
    assert!(decode(0x7c00).is_err());
    assert!(decode(0x7e00).is_err());
    assert!(encode(f64::NAN).is_err());
    assert!(encode(2.0).is_err());
    assert_eq!(
        crate::NORMAL_MOMENT_PSD_ERROR,
        10.0 / 4096.0 + 3.0 / (4096.0 * 4096.0)
    );
}
