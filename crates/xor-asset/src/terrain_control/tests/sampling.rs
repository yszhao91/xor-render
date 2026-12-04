use super::super::*;
use std::sync::Arc;
#[test]
fn rectangular_bilinear_uses_endpoint_grid_and_preserves_premultiplied_coverage() {
    let source = TerrainControlPayload::from_rgba(
        2,
        3,
        Arc::from([
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0, 0, 128, 0, 128, 64, 0, 0,
            64,
        ]),
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        sample_control(&source, [0., 0.]).unwrap(),
        TerrainControlSample {
            premultiplied_weights: [1., 0., 0.],
            coverage: 1.
        }
    );
    assert_eq!(
        sample_control(&source, [1., 0.5]).unwrap(),
        TerrainControlSample {
            premultiplied_weights: [0.; 3],
            coverage: 0.
        }
    );
    let mid = sample_control(&source, [0.5, 0.25]).unwrap();
    assert_eq!(mid.premultiplied_weights, [0.25, 0.25, 0.25]);
    assert_eq!(mid.coverage, 0.75);
    assert_eq!(
        sample_control(&source, [-4., 9.]).unwrap(),
        sample_control(&source, [0., 1.]).unwrap()
    );
    for uv in [[f32::NAN, 0.], [0., f32::INFINITY]] {
        assert!(sample_control(&source, uv).is_err());
    }
    for y in 0..17 {
        for x in 0..17 {
            let value = sample_control(&source, [x as f32 / 16., y as f32 / 16.]).unwrap();
            assert!(value
                .premultiplied_weights
                .iter()
                .all(|v| (0.0..=1.0).contains(v)));
            assert!(
                (value.premultiplied_weights.iter().sum::<f32>() - value.coverage).abs()
                    <= 3. * f32::EPSILON
            );
        }
    }
}
