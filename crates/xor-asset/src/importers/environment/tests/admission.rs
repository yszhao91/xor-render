//! 用独立u128公式验证48WH、头/文件、调用者旧Arc预算及checked溢出。
use super::*;
#[test]
fn cpu_peak_exact_limit_retained_source_and_file_limits_are_checked() {
    let mut context = EnvironmentImportContext {
        retained_source_bytes: 12345,
        ..Default::default()
    };
    let required = (48_u128 * 4096 * 2048
        + 32 * u128::from(context.max_header_bytes)
        + 2 * u128::from(context.max_header_line_bytes)
        + 4096
        + 128 * 1024 * 1024
        + 12345) as u64;
    context.max_cpu_peak_bytes = required;
    assert_eq!(
        context
            .admitted_peak_bytes(4096, 2048, 128 * 1024 * 1024)
            .unwrap(),
        required
    );
    context.max_cpu_peak_bytes = required - 1;
    assert!(
        matches!(context.admitted_peak_bytes(4096,2048,128*1024*1024),Err(EnvironmentImportError::Limit{resource:"HDR导入CPU峰值",required:r,max}) if r==required&&max==required-1)
    );
    assert!(matches!(
        context.admitted_peak_bytes(2, 1, 128 * 1024 * 1024 + 1),
        Err(EnvironmentImportError::Limit {
            resource: "HDR源文件",
            ..
        })
    ));
}
#[test]
fn requested_dimension_and_byte_overflow_are_rejected_without_allocation() {
    let context = EnvironmentImportContext {
        max_dimension: 5,
        ..Default::default()
    };
    assert!(matches!(
        context.admitted_peak_bytes(6, 3, 0),
        Err(EnvironmentImportError::Limit {
            resource: "HDR全景宽度",
            required: 6,
            max: 5
        })
    ));
    let context = EnvironmentImportContext {
        retained_source_bytes: u64::MAX,
        ..Default::default()
    };
    assert_eq!(
        context.admitted_peak_bytes(2, 1, 0),
        Err(EnvironmentImportError::CapacityOverflow)
    );
    assert_eq!(
        super::super::validation::byte_count(u32::MAX, u32::MAX, 16),
        Err(EnvironmentImportError::CapacityOverflow)
    );
}
#[test]
fn decode_rejects_cpu_limit_before_malformed_body_is_interpreted() {
    let source = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n";
    let mut context = EnvironmentImportContext::default();
    let required = context
        .admitted_peak_bytes(2, 1, source.len() as u64)
        .unwrap();
    context.max_cpu_peak_bytes = required - 1;
    assert!(matches!(
        super::super::decode::from_bytes(source, &Default::default(), &context),
        Err(EnvironmentImportError::Limit {
            resource: "HDR导入CPU峰值",
            ..
        })
    ));
}
