//! E组全 LUT 两阶独立 f64 求积、真实白炉及精确端点插值误差。
use super::*;

pub(super) fn lut_sample(pixels: &[[f64; 4]], nv: f64, roughness: f64) -> [f64; 2] {
    lut_sample_uv(
        pixels,
        [
            nv.clamp(0.0, 1.0),
            (roughness.clamp(0.04, 1.0) - 0.04) / 0.96,
        ],
    )
}

/// 真实GPU回读的f32 UV可直接供理想f64插值；这不是硬件filtering观察值。
pub(super) fn lut_sample_uv(pixels: &[[f64; 4]], uv: [f64; 2]) -> [f64; 2] {
    let px = uv[0] * 128.0 - 0.5;
    let py = uv[1] * 128.0 - 0.5;
    let x = px.floor() as i32;
    let y = py.floor() as i32;
    let (fx, fy) = (px - px.floor(), py - py.floor());
    let get =
        |dx: i32, dy: i32| pixels[((y + dy).clamp(0, 127) * 128 + (x + dx).clamp(0, 127)) as usize];
    let [a, b, c, d] = [get(0, 0), get(1, 0), get(0, 1), get(1, 1)];
    std::array::from_fn(|i| {
        (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy
    })
}

#[test]
#[ignore = "真实GPU：全128² DFG对独立131072二维格点/点，含两阶收敛与白炉"]
fn full_dfg_and_single_scatter_white_furnace_match_independent_integrals() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(1024, fixtures::Field::Constant([1.0; 3]), 1);
    let (mut renderer, outputs, _) =
        support::prepared(&device, &queue, &asset, "e36-dfg-production");
    let image = capture::read(&outputs.dfg, 0, 0, &device, &queue, "e36-dfg-raw");
    assert_eq!((image.width, image.height), (128, 128));
    let reference = oracle::dfg_table();
    assert_eq!(
        (reference.coarse.len(), reference.fine.len()),
        (16384, 16384)
    );
    let mut maximum = 0.0_f64;
    let mut squared = 0.0;
    let mut worst_index = [0_usize; 2];
    for (pixel, (actual, expected)) in image.pixels.iter().zip(&reference.fine).enumerate() {
        assert_eq!(&actual[2..], &[0.0, 1.0]);
        for axis in 0..2 {
            let error = (actual[axis] - expected[axis]).abs();
            if error > maximum {
                maximum = error;
                worst_index = [pixel, axis];
            }
            squared += error * error;
        }
    }
    let rmse = (squared / 32768.0).sqrt();
    let raw: Vec<u8> = reference
        .fine
        .iter()
        .flat_map(|v| v.iter().flat_map(|v| v.to_le_bytes()))
        .collect();
    super::super::image::save("e36-dfg-independent-f64-fine", "rg64f", &raw);
    let coarse: Vec<u8> = reference
        .coarse
        .iter()
        .flat_map(|v| v.iter().flat_map(|v| v.to_le_bytes()))
        .collect();
    super::super::image::save("e36-dfg-independent-f64-coarse", "rg64f", &coarse);
    let counts: Vec<u8> = reference
        .coarse_directions
        .iter()
        .zip(&reference.fine_directions)
        .flat_map(|(a, b)| a.to_le_bytes().into_iter().chain(b.to_le_bytes()))
        .collect();
    super::super::image::save(
        "e36-dfg-independent-directions-per-center",
        "rg32u",
        &counts,
    );
    let (mut scene, _) = fixtures::scene(&asset);
    scene.objects[0].material.inline_surface.base_color = [1.0; 4];
    scene.objects[0].material.inline_surface.metallic = 1.0;
    scene.objects[0].material.inline_surface.roughness = 1.0;
    renderer.set_scene(&scene);
    let metal = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    support::save_frame("e36-white-furnace-metal", &metal);
    let metal_center = support::center(&metal);
    let analytical = 1.0 - 2.0_f64.ln();
    let endpoint = lut_sample(&image.pixels, 1.0, 1.0).into_iter().sum::<f64>();
    scene.objects[0].material.inline_surface.metallic = 0.0;
    renderer.set_scene(&scene);
    let dielectric = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    support::save_frame("e36-white-furnace-dielectric", &dielectric);
    support::save_report(
        "e36-dfg-furnace-report",
        serde_json::json!({"group":"E","all_centers":16384,"base_coarse_directions":oracle::Grid::COARSE.directions(),"base_fine_directions":oracle::Grid::FINE.directions(),"actual_coarse_min":reference.coarse_directions.iter().min(),"actual_coarse_max":reference.coarse_directions.iter().max(),"actual_fine_min":reference.fine_directions.iter().min(),"actual_fine_max":reference.fine_directions.iter().max(),"max_abs":maximum,"rmse":rmse,"worst_pixel_axis":worst_index,"convergence_max":reference.max_convergence,"convergence_rmse":reference.rmse_convergence,"oracle_cpu_seconds":reference.elapsed_seconds,"oracle_vector_capacity_bytes":reference.vector_capacity_bytes,"process_working_set_before":reference.process_working_set_before,"process_working_set_after":reference.process_working_set_after,"process_working_set_peak":null,"physical_allocator_bytes":null,"metal_analytical":analytical,"metal_gpu":metal_center,"dfg_endpoint_actual":endpoint,"endpoint_bias":endpoint-analytical,"dielectric_gpu":support::center(&dielectric)}),
    );
    assert!(reference.max_convergence <= 0.0025);
    assert!(reference.rmse_convergence <= gates::DFG_RMSE / 4.0);
    assert!(maximum <= gates::DFG_ABSOLUTE && rmse <= gates::DFG_RMSE);
    for value in metal_center {
        assert!((value - analytical).abs() <= gates::FURNACE_ABSOLUTE);
    }
    for value in support::center(&dielectric) {
        assert!((value - 1.0).abs() <= gates::CONSTANT_RELATIVE + 2.0 * capture::half_ulp(1.0));
    }
}
