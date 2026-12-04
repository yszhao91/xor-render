//! 独立固定几何覆盖参考；局部反射只替物体镜面，天空仍属于原全局源。
use super::*;
pub(super) fn compare(
    actual: &target_budget::support::Capture,
    reflected: &target_budget::support::Capture,
    background: &target_budget::support::Capture,
) {
    let mut covered = 0;
    for y in 0..64 {
        for x in 0..64 {
            // fixture的原三角与正交2相机；像素中心重心域与GPU回读独立。
            let px = (x as f64 + 0.5) / 32.0 - 1.0;
            let py = 1.0 - (y as f64 + 0.5) / 32.0;
            let inside = (-0.75..=0.75).contains(&py) && px.abs() <= (0.75 - py) * 0.5;
            covered += usize::from(inside);
            let expected = if inside { reflected } else { background };
            let index = (y * 64 + x) as usize;
            assert_eq!(
                &actual.output[index * 4..][..4],
                &expected.output[index * 4..][..4],
                "({x},{y})实际RGBA必须与独立物体/全局天空参照逐字节相同"
            );
            assert_eq!(
                &actual.hdr[index * 8..][..8],
                &expected.hdr[index * 8..][..8],
                "({x},{y})实际HDR必须与独立物体/全局天空参照逐字节相同"
            );
        }
    }
    assert_eq!(covered, 1152);
    assert_ne!(
        &actual.hdr[..8],
        &reflected.hdr[..8],
        "局部探针不能替换全局天空"
    );
}
