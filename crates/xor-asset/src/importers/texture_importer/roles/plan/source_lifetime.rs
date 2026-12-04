//! 林地真实失败回执的阶段字节、硬边界与负控。
use super::*;

#[test]
fn released_woodland_capture_remains_charged_during_decode_only() {
    let settings = normal_settings();
    let source = 10_458_351;
    let retained = 825_020_664;
    let check = |compressed, limit| {
        joint(
            [2048, 2048],
            16_777_216,
            true,
            compressed,
            &settings,
            retained,
            limits(limit),
        )
    };
    let released = check(CompressedSource::DecodeOnly(source), 1 << 30).unwrap();
    assert_eq!(released.build, 1_071_094_893 + released.directories);
    assert_eq!(released.capture, 852_260_327 + released.directories);
    assert_eq!(released.peak, released.build);
    assert!(check(CompressedSource::DecodeOnly(source), released.peak).is_ok());
    assert!(check(CompressedSource::DecodeOnly(source), released.peak - 1).is_err());
    let conservative = check(CompressedSource::ThroughBuild(source), u64::MAX).unwrap();
    assert_eq!(released.capture, conservative.capture);
    assert_eq!(released.build + source, conservative.build);
    assert_eq!(released.encode + source, conservative.encode);
    assert_eq!(released.typed, conservative.typed);
    assert!(check(CompressedSource::ThroughBuild(source), 1 << 30).is_err());
    // 巨大的压缩文件仍在捕获阶段拒绝，不能借释放后的低峰放行解码。
    assert!(check(CompressedSource::DecodeOnly(1 << 30), 1 << 30).is_err());
}
