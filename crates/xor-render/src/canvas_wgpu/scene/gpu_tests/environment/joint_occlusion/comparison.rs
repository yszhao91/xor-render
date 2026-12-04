//! 所有实际及参考字节先落盘，再累计不同像素/首byte；零容差沿原same-device门禁。

pub(super) fn compare(
    label: &str,
    on: &super::super::support::frame::Capture,
    off: &super::super::support::frame::Capture,
) -> Vec<String> {
    super::super::support::save_frame(&format!("{label}-actual"), on);
    super::super::support::save_frame(&format!("{label}-reference"), off);
    let mut errors = Vec::new();
    for (name, a, b, stride) in [
        ("Color", &on.output, &off.output, 4),
        ("HDR", &on.hdr, &off.hdr, 8),
    ] {
        let first = (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i));
        let count = a
            .chunks(stride)
            .zip(b.chunks(stride))
            .filter(|(a, b)| a != b)
            .count()
            + a.len().div_ceil(stride).abs_diff(b.len().div_ceil(stride));
        if first.is_some() {
            errors.push(format!(
                "{label} {name}不同像素={count} 首byte={first:?} 长度={}/{}",
                a.len(),
                b.len()
            ));
        }
    }
    for (mode, capture) in [("ON", on), ("OFF", off)] {
        if capture.hdr.len() != 64 * 64 * 8 || capture.output.len() != 64 * 64 * 4 {
            errors.push(format!("{label} {mode}实际输出尺寸不符"));
        }
        if capture
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|p| p[..6].iter().any(|&b| b != 0))
            .count()
            <= 16
        {
            errors.push(format!("{label} {mode}没有足够非零真实HDR几何"));
        }
        if capture
            .hdr
            .as_chunks::<2>()
            .0
            .iter()
            .any(|b| !super::super::super::hdr_probe::half(u16::from_le_bytes(*b)).is_finite())
        {
            errors.push(format!("{label} {mode}实际HDR含非有限half"));
        }
    }
    errors
}
