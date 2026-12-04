//! D组亚源pixel通量：专门报告损失，不把可解析场的门禁推广到小太阳。
use super::*;

#[test]
#[ignore = "真实GPU：1x1/2x2原全景亮斑/经向压缩极点，独立质量开放报告"]
fn subpixel_hdr_spots_report_losses_separately_from_resolvable_group() {
    let (device, queue) = device(false);
    let mut report = Vec::new();
    for width in [1024_u32, 4096] {
        let height = width / 2;
        for side in [1_u32, 2] {
            for (case, [x, y]) in [
                [width / 2, height / 2],
                [0, height / 2],
                [width / 4, 0],
                [width * 3 / 4, height - side],
            ]
            .into_iter()
            .enumerate()
            {
                let mut pixels = vec![[0.0, 0.0, 0.0, 1.0]; (width * height) as usize];
                for dy in 0..side {
                    for dx in 0..side {
                        pixels[((y + dy) * width + (x + dx) % width) as usize] =
                            [1024.0, 1024.0, 1024.0, 1.0];
                    }
                }
                let asset =
                    fixtures::from_pixels(width, pixels.into(), u64::from(side * 4 + case as u32));
                let label = format!("e36-D-w{width}-side{side}-case{case}");
                let (_, outputs, actual) =
                    support::prepared(&device, &queue, &asset, &format!("{label}-production"));
                let raw = oracle::Panorama::from_float(width, height, asset.rgba32f());
                let original_energy = raw.pixel_energy();
                let mut energies = Vec::new();
                let mut worst_loss = 0.0_f64;
                for mip in 0..outputs.source_mip_count {
                    let cube = capture::cube(
                        outputs.source_cube.as_ref().unwrap(),
                        mip,
                        &device,
                        &queue,
                        &label,
                    );
                    let energy = cube.energy();
                    worst_loss = worst_loss.max(1.0 - energy[0] / original_energy[0]);
                    energies.push(energy);
                }
                report.push(serde_json::json!({"width":width,"side":side,"origin":[x,y],"original_pixel_energy":original_energy,"continuous_energy_2":raw.integrate(None,2),"continuous_energy_4":raw.integrate(None,4),"mip_energies":energies,"worst_fractional_loss":worst_loss,"final_hdr_fixed_surface":support::center(&actual),"quality_status":if worst_loss > gates::ENERGY_RELATIVE {"OPEN_SUBPIXEL_QUALITY"} else {"THIS_CASE_WITHIN_C_LIMIT_ONLY"}}));
            }
        }
    }
    support::save_report(
        "e36-D-subpixel-independent-report",
        serde_json::json!({"group":"D","not_a_C_pass":true,"cases":report}),
    );
}
