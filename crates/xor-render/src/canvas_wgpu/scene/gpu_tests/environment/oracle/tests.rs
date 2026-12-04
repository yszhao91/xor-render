//! 只验证独立参考自身的解析合同，不当作 GPU 能力证据。
use super::*;
use std::f64::consts::PI;

#[test]
fn independent_solid_angles_cover_sphere_and_six_axes() {
    for size in [1, 3, 16, 37] {
        let sum: f64 = (0..size)
            .flat_map(|y| (0..size).map(move |x| cube_omega(x, y, size)))
            .sum();
        assert!((sum * 6.0 - 4.0 * PI).abs() < 1e-12);
    }
    for (face, direction) in [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(cube_direction(face as u32, 0.5, 0.5), direction);
    }
}

#[test]
fn original_panorama_area_wrap_and_poles_are_independent() {
    let rgba = [[2.0, 0.25, 1024.0, 1.0]; 8 * 4];
    let panorama = Panorama::from_float(8, 4, &rgba);
    for energy in [panorama.pixel_energy(), panorama.integrate(None, 2)] {
        for (value, reference) in energy.into_iter().zip([2.0, 0.25, 1024.0]) {
            assert!((value / (4.0 * PI) - reference).abs() < 1e-10);
        }
    }
    for uv in [[-0.1, 0.0], [0.9, 0.0], [1.0, 1.0], [0.0, 1.0]] {
        assert_eq!(panorama.sample_uv(uv[0], uv[1]), [2.0, 0.25, 1024.0]);
    }
}

#[test]
fn tensor_diffuse_and_full_brdf_have_separate_white_furnace_contracts() {
    let grid = Grid {
        polar: 1024,
        azimuth: 64,
    };
    let area = sphere(
        |_| [1.0; 3],
        Grid {
            polar: 16,
            azimuth: 32,
        },
    );
    for value in area {
        assert!((value - 4.0 * PI).abs() < 1e-12);
    }
    let diffuse = diffuse(|_| [1.0; 3], [0.0, 0.0, 1.0], grid);
    for value in diffuse {
        assert!((value - 1.0).abs() < 1e-12);
    }
    let spec = full_specular(
        |_| [1.0; 3],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        1.0,
        [1.0; 3],
        grid,
    );
    for value in spec {
        assert!((value - (1.0 - 2.0_f64.ln())).abs() < 1e-5);
    }
    assert_eq!(
        full_specular(
            |_| [1.0; 3],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            1.0,
            [1.0; 3],
            grid
        ),
        [0.0; 3]
    );
}
