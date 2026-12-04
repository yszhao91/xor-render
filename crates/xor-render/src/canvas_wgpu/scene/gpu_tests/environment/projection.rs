//! 真实source32半值与RGBA32F投影；门槛预选固定，不修改C/E独立参考。
use super::*;
use std::f64::consts::PI;

const EPS: f64 = f32::EPSILON as f64;
const DIRECTION_EPS: f64 = 16.0 * EPS;
const NORM_EPS: f64 = 32.0 * EPS;
const OMEGA_EPS: f64 = 64.0 * EPS;
const WEIGHT_EPS: f64 = 80.0 * EPS;

/// 相邻正f32的间隔独立计算；含零/负方向，不使用生产转换函数。
fn ulp(reference: f64) -> f64 {
    let rounded = reference.abs() as f32;
    f64::from(f32::from_bits(rounded.to_bits() + 1)) - f64::from(rounded)
}

#[test]
#[ignore = "真实GPU：V2六面6144投影方向/固体角/LΩ、黑/常量/65504实际RGBA32F"]
fn projection_grids_match_independent_f64_geometry_and_real_source_half() {
    let (device, queue) = device(false);
    for (case, width, field) in [
        ("black", 8, fixtures::Field::Constant([0.0; 3])),
        (
            "constant",
            1024,
            fixtures::Field::Constant([0.25, 2.0, 10.0]),
        ),
        ("maximum", 8, fixtures::Field::Constant([65504.0; 3])),
        ("direction", 1024, fixtures::Field::Direction),
    ] {
        let label = format!("e36-v2-projection-{case}");
        let asset = fixtures::analytic(width, field, 1);
        let (mut renderer, outputs, actual) = support::prepared(&device, &queue, &asset, &label);
        let diag = renderer.diagnostics().environment.clone();
        assert_eq!(diag.cook_algorithm_revision, Some(2));
        let radiance = outputs.projection_radiance.as_ref().unwrap();
        let directions = outputs.projection_directions.as_ref().unwrap();
        assert!(!radiance.lease.same_allocation(&directions.lease));
        let mip = outputs.source_cube_size.ilog2() - 5;
        let source = capture::cube(
            outputs.source_cube.as_ref().unwrap(),
            mip,
            &device,
            &queue,
            &format!("{label}-source32"),
        );
        assert_eq!(source.size, 32);
        // 先保存两grid全部原始层；任意首个数值失败也能独立复核剩余面。
        let weighted: [Vec<[f64; 4]>; 6] = std::array::from_fn(|face| {
            capture_projection::read(
                radiance,
                face as u32,
                &device,
                &queue,
                &format!("{label}-radiance-face{face}"),
            )
        });
        let unit: [Vec<[f64; 4]>; 6] = std::array::from_fn(|face| {
            capture_projection::read(
                directions,
                face as u32,
                &device,
                &queue,
                &format!("{label}-directions-face{face}"),
            )
        });
        support::save_report(
            &format!("{label}-layout"),
            serde_json::json!({
                "grid_format":"RGBA32Float little-endian", "extent":[32,32,6],
                "face_order":["+X","-X","+Y","-Y","+Z","-Z"],
                "radiance_channels":["LrΩ","LgΩ","LbΩ","Ω"],
                "direction_channels":["unit.x","unit.y","unit.z","0"],
                "solid_angle_unit":"steradian", "source_mip":mip,
                "actual_gpu_bytes_per_grid":radiance.lease.bytes(),
            }),
        );
        let mut maxima = [0.0_f64; 4]; // 方向绝对、长度、Ω相对、LΩ相对。
        let mut omega_sum = 0.0;
        let mut reference_omega_sum = 0.0;
        let mut omega_bound = 0.0;
        let mut energy = [0.0; 3];
        let mut reference_energy = [0.0; 3];
        let mut energy_bound = [0.0; 3];
        for face in 0..6 {
            let weighted = &weighted[face as usize];
            let unit = &unit[face as usize];
            assert_eq!((weighted.len(), unit.len()), (1024, 1024));
            for y in 0..32 {
                for x in 0..32 {
                    let index = (y * 32 + x) as usize;
                    let w = weighted[index];
                    let n = unit[index];
                    let reference = oracle::cube_direction(
                        face,
                        (f64::from(x) + 0.5) / 32.0,
                        (f64::from(y) + 0.5) / 32.0,
                    );
                    for axis in 0..3 {
                        let error = (n[axis] - reference[axis]).abs();
                        maxima[0] = maxima[0].max(error);
                        assert!(
                            error <= DIRECTION_EPS + 2.0 * ulp(reference[axis]),
                            "{label} face{face} ({x},{y}) axis{axis} direction {error}"
                        );
                    }
                    assert_eq!(n[3], 0.0);
                    let norm_error =
                        (oracle::dot([n[0], n[1], n[2]], [n[0], n[1], n[2]]).sqrt() - 1.0).abs();
                    maxima[1] = maxima[1].max(norm_error);
                    assert!(norm_error <= NORM_EPS);
                    let omega = oracle::cube_omega(x, y, 32);
                    assert!(w[3] > 0.0);
                    let error = (w[3] - omega).abs();
                    maxima[2] = maxima[2].max(error / omega);
                    let bound = OMEGA_EPS * omega + 2.0 * ulp(omega);
                    assert!(
                        error <= bound,
                        "{label} face{face} ({x},{y}) Ω error={error}"
                    );
                    omega_sum += w[3];
                    reference_omega_sum += omega;
                    omega_bound += bound;
                    let half = source.faces[face as usize].pixels[index];
                    for axis in 0..3 {
                        let reference = half[axis] * omega;
                        let error = (w[axis] - reference).abs();
                        let bound = WEIGHT_EPS * reference + 2.0 * ulp(reference);
                        assert!(w[axis] >= 0.0);
                        if reference == 0.0 {
                            assert_eq!(w[axis], 0.0);
                        } else {
                            maxima[3] = maxima[3].max(error / reference);
                        }
                        assert!(
                            error <= bound,
                            "{label} face{face} ({x},{y}) axis{axis} LΩ error={error}"
                        );
                        energy[axis] += w[axis];
                        reference_energy[axis] += reference;
                        energy_bound[axis] += bound;
                    }
                }
            }
        }
        assert!(
            (omega_sum - 4.0 * PI).abs() <= omega_bound + (reference_omega_sum - 4.0 * PI).abs()
        );
        for axis in 0..3 {
            assert!((energy[axis] - reference_energy[axis]).abs() <= energy_bound[axis]);
        }
        let (scene, assets) = fixtures::scene(&asset);
        let expected = state::fresh(&device, &queue, &scene, &assets, support::config());
        support::save_frame(&format!("{label}-fresh"), &expected);
        assert_eq!(actual, expected);
        drop(outputs);
        state::settle(&mut renderer, &device, &queue);
        let ready = renderer.scene.environment.test_outputs().unwrap();
        assert!(ready.projection_radiance.is_none() && ready.projection_directions.is_none());
        support::save_report(
            &format!("{label}-geometry"),
            serde_json::json!({
                "texels":6144, "source_mip":mip, "source_cube_size":diag.source_cube_size,
                "algorithm_revision":diag.cook_algorithm_revision,
                "grid_format":"RGBA32Float", "grid_extent":[32,32,6],
                "radiance_units":"source half radiance times steradians; alpha steradians",
                "direction_units":"unit world direction; alpha zero",
                "max_errors_direction_abs_norm_omega_rel_weight_rel":maxima,
                "omega_sum":omega_sum, "omega_reference_4pi":4.0*PI,
                "weighted_rgb_energy":energy, "source_half_f64_energy":reference_energy,
                "epsilon_budgets":[16,32,64,80], "extra_ulp":2,
                "original_hdr_quality_gates_unchanged":true,
            }),
        );
    }
}
