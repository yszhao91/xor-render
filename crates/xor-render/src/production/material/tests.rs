//! glTF作者范围与既有生产范围共用一次校验；BRDF稳定下界不回写作者数据。
use super::*;

#[test]
fn roughness_zero_and_finite_signed_normal_scale_are_author_values() {
    for scale in [-f32::MAX, -6.0, -0.0, 0.0, 6.0, f32::MAX] {
        let surface = RenderMaterialSurface {
            roughness: 0.0,
            normal_scale: scale,
            ..Default::default()
        };
        surface.validate().unwrap();
        assert_eq!(surface.normal_scale.to_bits(), scale.to_bits());
        assert_eq!(surface.roughness.to_bits(), 0);
    }
    for scale in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            RenderMaterialSurface {
                normal_scale: scale,
                ..Default::default()
            }
            .validate(),
            Err(RenderMaterialValidationError::NonFiniteParameter)
        );
    }
    for roughness in [-0.01, 1.01] {
        assert_eq!(
            RenderMaterialSurface {
                roughness,
                ..Default::default()
            }
            .validate(),
            Err(RenderMaterialValidationError::ParameterOutOfRange)
        );
    }
    for strength in [-0.01, 1.01] {
        assert_eq!(
            RenderMaterialSurface {
                occlusion_strength: strength,
                ..Default::default()
            }
            .validate(),
            Err(RenderMaterialValidationError::ParameterOutOfRange)
        );
    }
}
