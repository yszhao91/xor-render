//! 原输出资格的纯策略测试；不冒充GPU像素或租约原子性。
use super::*;
#[test]
fn existing_surface_outputs_stay_supported_and_native_unsupported_combinations_are_typed() {
    for (outputs, taa) in [
        (CanvasAuxiliaryOutputs::NONE, false),
        (
            CanvasAuxiliaryOutputs {
                depth: true,
                object_id: true,
                ..Default::default()
            },
            false,
        ),
        (
            CanvasAuxiliaryOutputs {
                normal_roughness: true,
                ..Default::default()
            },
            false,
        ),
        (
            CanvasAuxiliaryOutputs {
                motion_vectors: true,
                ..Default::default()
            },
            false,
        ),
        (CanvasAuxiliaryOutputs::NONE, true),
    ] {
        assert!(
            validate_outputs(false, outputs, taa).is_ok(),
            "旧表面资格不能改变"
        );
        let unsupported = outputs.normal_roughness || outputs.motion_vectors || taa;
        match validate_outputs(true, outputs, taa) {
            Err(CanvasRenderError::UnsupportedNativePrimitive { .. }) => assert!(unsupported),
            Ok(()) => assert!(!unsupported),
            Err(other) => panic!("必须保typed资格错误: {other}"),
        }
    }
}
