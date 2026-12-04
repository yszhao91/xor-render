//! checked有界双buffer描述额与原48N准入保持；不以描述字节宣称RSS。
use super::*;
use crate::production::environment_assets::quantization::work_components;
use xor_asset::{EnvironmentImportContext, EnvironmentImportError};

#[test]
fn work_buffers_shrink_for_small_payload_and_check_component_overflow() {
    for pixels in [0_usize, 2, 968, 1024, 1058, 2048, 8_388_608] {
        let components = work_components(pixels).unwrap();
        assert_eq!(components, (4 * pixels).min(4096));
        assert!(6 * components <= 24 * pixels);
        assert!(16 * pixels + 8 * pixels + 6 * components <= 48 * pixels);
    }
    assert!(matches!(
        work_components(usize::MAX),
        Err(EnvironmentAssetError::CapacityOverflow)
    ));
    assert!(matches!(
        work_components(usize::MAX / 4 + 1),
        Err(EnvironmentAssetError::CapacityOverflow)
    ));
}

#[test]
fn original_48n_admission_accepts_exact_capacity_and_rejects_one_less_or_overflow() {
    let default = EnvironmentImportContext::default();
    let header = 32 * default.max_header_bytes + 2 * default.max_header_line_bytes + 4096;
    for (width, height, file_bytes) in [(2, 1, 0), (46, 23, 8), (4096, 2048, 1_107_476)] {
        let required = 48 * u64::from(width) * u64::from(height) + header + file_bytes;
        let mut context = default;
        context.max_cpu_peak_bytes = required;
        assert_eq!(
            context
                .admitted_peak_bytes(width, height, file_bytes)
                .unwrap(),
            required
        );
        context.max_cpu_peak_bytes -= 1;
        assert!(
            matches!(context.admitted_peak_bytes(width, height, file_bytes), Err(EnvironmentImportError::Limit { resource: "HDR导入CPU峰值", required: actual, max }) if actual == required && max + 1 == required)
        );
    }
    assert_eq!(
        default.admitted_peak_bytes(4096, 2048, 1_107_476).unwrap(),
        405_870_100
    );
    let overflow = EnvironmentImportContext {
        retained_source_bytes: u64::MAX,
        ..default
    };
    assert!(matches!(
        overflow.admitted_peak_bytes(2, 1, 0),
        Err(EnvironmentImportError::CapacityOverflow)
    ));
}
