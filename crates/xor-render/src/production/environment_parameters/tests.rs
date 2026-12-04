//! 固定64B布局/小端words/单位与90度逆旋转，并检查正交正行列式。
use super::*;
use crate::canvas_scene::EnvironmentMode;
#[test]
fn environment_uniform_abi_has_exact_size_offsets_and_modes() {
    assert_eq!(std::mem::size_of::<EnvironmentParameters>(), 64);
    assert_eq!(
        std::mem::offset_of!(EnvironmentParameters, world_to_environment),
        0
    );
    assert_eq!(
        std::mem::offset_of!(EnvironmentParameters, intensity_max_lod_mode),
        48
    );
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::Disabled,
        intensity: 2.0,
        ..Default::default()
    };
    let parameters = EnvironmentParameters::new(&input, 8.0).unwrap();
    assert_eq!(
        parameters.world_to_environment,
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0]
        ]
    );
    let words = bytemuck::bytes_of(&parameters)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| u32::from_ne_bytes(*v))
        .collect::<Vec<_>>();
    assert_eq!(
        &words[12..],
        [2.0_f32.to_bits(), 8.0_f32.to_bits(), 1.0_f32.to_bits(), 0]
    );
}
#[test]
fn ninety_degree_world_to_environment_is_inverse_with_positive_determinant() {
    let input = CanvasSceneEnvironment {
        rotation_xyzw: [0.0, 1.0, 0.0, 1.0],
        ..Default::default()
    };
    let matrix = EnvironmentParameters::new(&input, 8.0)
        .unwrap()
        .world_to_environment;
    let result = matrix.map(|row| row[0]);
    for (actual, expected) in result.into_iter().zip([0.0, 0.0, 1.0]) {
        assert!((actual - expected).abs() < 1e-6);
    }
    for (a, row_a) in matrix.iter().enumerate() {
        for (b, row_b) in matrix.iter().enumerate() {
            let dot = row_a[..3]
                .iter()
                .zip(&row_b[..3])
                .map(|(left, right)| f64::from(*left) * f64::from(*right))
                .sum::<f64>();
            assert!((dot - f64::from(u8::from(a == b))).abs() < 1e-6);
        }
    }
    let [a, b, c] = matrix;
    let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
        + a[2] * (b[0] * c[1] - b[1] * c[0]);
    assert!((det - 1.0).abs() < 1e-6);
}
#[test]
fn uniform_rejects_nonfinite_lod_and_preserves_invalid_environment_errors() {
    for lod in [f32::NAN, f32::INFINITY, -1.0] {
        assert_eq!(
            EnvironmentParameters::new(&Default::default(), lod),
            Err(CanvasEnvironmentError::InvalidMaxLod)
        );
    }
    let input = CanvasSceneEnvironment {
        rotation_xyzw: [0.0; 4],
        ..Default::default()
    };
    assert_eq!(
        EnvironmentParameters::new(&input, 8.0),
        Err(CanvasEnvironmentError::ZeroRotation)
    );
    for intensity in [0.0, 65504.0] {
        assert_eq!(
            EnvironmentParameters::new(
                &CanvasSceneEnvironment {
                    intensity,
                    ..Default::default()
                },
                0.0
            )
            .unwrap()
            .intensity_max_lod_mode[0],
            intensity
        );
    }
}
