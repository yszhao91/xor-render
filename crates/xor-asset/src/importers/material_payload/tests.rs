use super::*;
#[test]
fn authored_zero_roughness_and_finite_signed_normal_scale_match_production_domain() {
    for scale in [-f32::MAX, -6.0, 0.0, 6.0, f32::MAX] {
        let mut payload = MaterialPayload::default();
        payload.parameters.roughness = Some(0.0);
        payload.parameters.normal_scale = Some(scale);
        assert!(payload.validate().is_ok());
    }
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut payload = MaterialPayload::default();
        payload.parameters.normal_scale = Some(invalid);
        assert!(payload.validate().is_err());
    }
    for invalid in [-0.01, 1.01] {
        let mut payload = MaterialPayload::default();
        payload.parameters.roughness = Some(invalid);
        assert!(payload.validate().is_err());
    }
}
