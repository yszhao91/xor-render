//! B/C/D方向、能量与有限角域质量分组；D报告绝不升级为C通过。
use super::*;

#[test]
#[ignore = "真实GPU：解析连续方向场Cube六轴/边/角/极点/Uwrap真实FS"]
fn continuous_field_has_correct_orientation_and_cross_face_sampling() {
    let (device, queue) = device(false);
    let field = fixtures::Field::Direction;
    let asset = fixtures::analytic(1024, field, 1);
    let (_, outputs, _) = support::prepared(&device, &queue, &asset, "e36-direction-production");
    let source = outputs.source_cube.as_ref().unwrap();
    let cube = capture::cube(source, 0, &device, &queue, "e36-direction-source");
    let raw = oracle::Panorama::from_float(asset.width(), asset.height(), asset.rgba32f());
    gates::assert_energy("direction source", cube.energy(), raw.pixel_energy());
    let mut worst = 0.0_f64;
    for (face, image) in cube.faces.iter().enumerate() {
        for y in 0..cube.size {
            for x in 0..cube.size {
                let n = oracle::cube_direction(
                    face as u32,
                    (f64::from(x) + 0.5) / f64::from(cube.size),
                    (f64::from(y) + 0.5) / f64::from(cube.size),
                );
                let expected = field.sample(n);
                let actual = image.pixels[(y * cube.size + x) as usize];
                for i in 0..3 {
                    worst = worst.max((actual[i] - expected[i]).abs());
                }
            }
        }
    }
    assert!(worst <= gates::DIRECTION_ABSOLUTE, "连续场最大误差={worst}");
    let mut directions = characteristic_directions();
    for longitude in [1e-7, -1e-7] {
        directions.push(oracle::unit([-1.0, 0.0, longitude]));
        directions.push(oracle::unit([longitude, 1.0, 1e-7]));
        directions.push(oracle::unit([longitude, -1.0, 1e-7]));
    }
    let queries: Vec<_> = directions
        .iter()
        .map(|n| [n[0] as f32, n[1] as f32, n[2] as f32, 0.0])
        .collect();
    let sampled =
        capture::cube_samples(source, &queries, &device, &queue, "e36-direction-fs-seams");
    for (actual, direction) in sampled.iter().zip(directions) {
        for (value, expected) in actual[..3].iter().zip(field.sample(direction)) {
            assert!((value - expected).abs() <= gates::DIRECTION_ABSOLUTE);
        }
    }
    support::save_report(
        "e36-direction-report",
        serde_json::json!({"group":"B","max_abs":worst,"gate":gates::DIRECTION_ABSOLUTE}),
    );
}

pub(super) fn characteristic_directions() -> Vec<[f64; 3]> {
    let mut result = Vec::new();
    // 六中心、十二条边、八角；另加近极点旋转，不只测一个有利朝向。
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    result.push(oracle::unit([f64::from(x), f64::from(y), f64::from(z)]));
                }
            }
        }
    }
    result.push(oracle::unit([0.01, 1.0, 0.03]));
    result.push(oracle::unit([-0.03, -1.0, 0.01]));
    result
}

pub(super) fn resolvable_gaussians(width: u32) {
    let (device, queue) = device(false);
    let size = (width.div_ceil(4)).next_power_of_two().max(256);
    let sigma = 8.0 / f64::from(size) / (2.0 * (2.0 * 2.0_f64.ln()).sqrt());
    let mut report = Vec::new();
    for (case, direction) in characteristic_directions().into_iter().enumerate() {
        let field = fixtures::Field::Gaussian { direction, sigma };
        let asset = fixtures::analytic(width, field, case as u64 + 1);
        let label = format!("e36-C-w{width}-case{case}");
        let (_, outputs, actual) =
            support::prepared(&device, &queue, &asset, &format!("{label}-production"));
        let raw = oracle::Panorama::from_float(asset.width(), asset.height(), asset.rgba32f());
        let pixel_energy = raw.pixel_energy();
        let mut energies = Vec::new();
        for mip in 0..outputs.source_mip_count {
            let cube = capture::cube(
                outputs.source_cube.as_ref().unwrap(),
                mip,
                &device,
                &queue,
                &label,
            );
            let energy = cube.energy();
            gates::assert_energy(&format!("{label}-mip{mip}"), energy, pixel_energy);
            energies.push(energy);
        }
        let expected_coarse = raw.integrate(Some(direction), 2);
        let expected_fine = raw.integrate(Some(direction), 4);
        gates::assert_converged(
            &label,
            expected_coarse,
            expected_fine,
            gates::DIFFUSE_RELATIVE,
        );
        let query = [[
            direction[0] as f32,
            direction[1] as f32,
            direction[2] as f32,
            0.0,
        ]];
        let diffuse = capture::cube_samples(
            &outputs.diffuse,
            &query,
            &device,
            &queue,
            &format!("{label}-diffuse-fs"),
        )[0];
        for i in 0..3 {
            assert!(
                gates::relative(diffuse[i], expected_fine[i]) <= gates::DIFFUSE_RELATIVE,
                "{label} diffuse={diffuse:?} original-source={expected_fine:?}"
            );
        }
        report.push(serde_json::json!({"case":case,"direction":direction,"fwhm_source_texels":4.0,"source_pixel_energy":pixel_energy,"mip_energies":energies,"diffuse":diffuse,"original_diffuse_coarse":expected_coarse,"original_diffuse_fine":expected_fine,"final_hdr":support::center(&actual)}));
    }
    support::save_report(
        &format!("e36-C-w{width}-report"),
        serde_json::json!({"group":"C","width":width,"source_cube_size":size,"sigma_radians":sigma,"cases":report}),
    );
}

#[test]
#[ignore = "真实GPU：默认源可解析Gaussian六中心/12边/8角/Uwrap/极点逐mip能量与原源diffuse"]
fn resolvable_default_source_gaussians_pass_frozen_energy_gates() {
    resolvable_gaussians(1024);
}

#[test]
#[ignore = "真实GPU：最大4K源同角域Gaussian/空间mips，单独测量不冒称默认成本"]
fn resolvable_maximum_source_gaussians_pass_frozen_energy_gates() {
    resolvable_gaussians(4096);
}
