//! 分开观测：真实GPU过滤→f64 FS代数，理想过滤误差，以及原源独立参考。
use super::*;

mod native_format;
mod precision;
mod quantization;
mod reference;

fn indirect(
    diffuse: [f64; 4],
    prefilter: [f64; 4],
    dfg: [f64; 2],
    base: [f64; 3],
    metal: f64,
    intensity: f64,
) -> [f64; 3] {
    std::array::from_fn(|i| {
        let f0 = 0.04 * (1.0 - metal) + base[i].clamp(0.0, 1.0) * metal;
        let ess = (f0 * dfg[0] + dfg[1]).clamp(0.0, 1.0);
        intensity
            * (prefilter[i] * ess
                + diffuse[i] * (1.0 - ess) * base[i].clamp(0.0, 1.0) * (1.0 - metal))
    })
}

#[test]
#[ignore = "真实GPU：20点实际Scene输入/DFG过滤/FS代数，原源参考未收敛保持OPEN"]
fn production_split_sum_has_explicit_lut_lod_and_precision_errors() {
    let (device, queue) = device(false);
    let field = fixtures::Field::Gaussian {
        direction: oracle::unit([-0.35, 0.1, 1.0]),
        sigma: 0.06,
    };
    let asset = fixtures::analytic(4096, field, 1);
    let (mut renderer, outputs, _) =
        support::prepared(&device, &queue, &asset, "e36-F-max-source-production");
    let raw = oracle::Panorama::from_float(asset.width(), asset.height(), asset.rgba32f());
    let lut = capture::read(&outputs.dfg, 0, 0, &device, &queue, "e36-F-actual-dfg");
    let (mut scene, _) = fixtures::scene(&asset);
    scene.objects[0].material.inline_surface.metallic = 0.5;
    let mut reports = Vec::new();
    let mut original_gate_failures = Vec::new();
    let mut strict_input_failures = Vec::new();
    let mut strict_domain_failures = Vec::new();
    for r in [0.04_f32, 0.1, 0.25, 0.5, 1.0] {
        for nv in [0.02_f32, 0.2, 0.5, 1.0] {
            let vx = (1.0 - nv * nv).sqrt();
            scene.camera.as_mut().unwrap().position = [vx * 3.0, 0.0, nv * 3.0];
            // 掠射时保持中心真实覆盖；N仍+Z，不用背景色冒充物体结果。
            scene.objects[0].scale[0] = 1.0 / nv;
            scene.objects[0].material.inline_surface.roughness = r;
            renderer.set_scene(&scene);
            let label = format!("e36-F-r{r}-nv{nv}");
            let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
                .unwrap()
                .submit(&device, &queue);
            support::save_frame(&format!("{label}-production"), &actual);
            let input = capture::fragment_inputs(&renderer, &device, &queue, &label);
            let normal = input.normal.map(f64::from);
            let view = input.view.map(f64::from);
            let eps = f64::from(f32::EPSILON);
            let finite = normal
                .into_iter()
                .chain(view)
                .chain(input.dfg)
                .chain(input.base)
                .chain(input.diffuse)
                .chain(input.prefilter)
                .chain(input.indirect)
                .chain(input.encoded)
                .chain(input.uv.map(f64::from))
                .chain([
                    f64::from(input.no_v),
                    f64::from(input.roughness),
                    f64::from(input.lod),
                    f64::from(input.metallic),
                    f64::from(input.occlusion),
                    f64::from(input.intensity),
                ])
                .all(f64::is_finite);
            let normal_ok = normal
                .into_iter()
                .zip([0.0, 0.0, 1.0])
                .all(|(a, b)| (a - b).abs() <= 8.0 * eps);
            let view_ok = (oracle::dot(view, view) - 1.0).abs() <= 32.0 * eps
                && view[1].abs() <= 8.0 * eps
                && input.no_v > 0.0
                && input.no_v <= 1.0;
            let uv_ok = (input.uv[0] - input.no_v.clamp(0.0, 1.0)).abs() <= 8.0 * f32::EPSILON
                && (input.uv[1] - (input.roughness - 0.04) / 0.96).abs() <= 8.0 * f32::EPSILON;
            let scalars_ok = input.roughness == r
                && input.metallic == 0.5
                && input.occlusion == 1.0
                && input.intensity == 1.0;
            let alpha_ok = [
                input.base[3],
                input.diffuse[3],
                input.prefilter[3],
                input.indirect[3],
                input.encoded[3],
            ]
            .into_iter()
            .all(|a| a == 1.0);
            let unclamped = input.indirect[..3]
                .iter()
                .all(|raw| (0.0..=65504.0).contains(&(raw / 64.0)));
            let base: [f32; 3] = scene.objects[0].material.inline_surface.base_color[..3]
                .try_into()
                .unwrap();
            let base = base.map(f64::from);
            // 固定WhiteSrgb/VS白色/N+Z链必须保持fixture基色，不能由自洽参考吸收错误tint。
            let base_matches_fixture = input.base[..3] == base;
            let input_report = serde_json::json!({
                "nominal_roughness":r,"nominal_NoV":nv,"pixel_center":[32.5,32.5],
                "actual_normal":normal,"actual_view":view,"actual_NoV":input.no_v,
                "actual_roughness":input.roughness,"actual_DFG_UV":input.uv,"actual_prefilter_LOD":input.lod,
                "actual_DFG_filtering":input.dfg,
                "actual_base32F":input.base,"actual_diffuse32F":input.diffuse,"actual_prefilter32F":input.prefilter,
                "actual_original_indirect32F":input.indirect,"actual_original_encode_hdr32F":input.encoded,
                "actual_metallic":input.metallic,"actual_occlusion":input.occlusion,"actual_intensity":input.intensity,
                "finite":finite,"normal_plus_Z":normal_ok,"unit_view":view_ok,"UV_contract":uv_ok,
                "fixed_fixture_scalars":scalars_ok,"geometry_count":1,"production_VS_Scene_BG":true,
                "five_new_alpha_one":alpha_ok,"unclamped_HDR_domain":unclamped,
                "fixture_base":base,"actual_base_matches_fixture":base_matches_fixture,
            });
            // 先保存实际输入；覆盖或输入失败也保留原件，不能先将其当成合法参考。
            support::save_report(&format!("{label}-inputs"), input_report.clone());
            if !(finite
                && normal_ok
                && view_ok
                && uv_ok
                && scalars_ok
                && alpha_ok
                && unclamped
                && base_matches_fixture)
            {
                strict_input_failures.push(label.clone());
                let report = serde_json::json!({"inputs":input_report,"status":"INVALID_OBSERVED_INPUT",
                    "original_gate_not_evaluated":true,"acceptance":"FAIL"});
                support::save_report(&format!("{label}-report"), report.clone());
                reports.push(report);
                continue;
            }
            // N=+Z已实测；反射方向来自GPU的V，不来自名义NoV或CPU camera近似。
            let reflection = [-input.view[0], -input.view[1], input.view[2]];
            let prefilter = capture::cube_samples(
                &outputs.prefilter,
                &[[reflection[0], reflection[1], reflection[2], input.lod]],
                &device,
                &queue,
                &format!("{label}-prefilter-sample"),
            )[0];
            let diffuse = capture::cube_samples(
                &outputs.diffuse,
                &[[input.normal[0], input.normal[1], input.normal[2], 0.0]],
                &device,
                &queue,
                &format!("{label}-diffuse-sample"),
            )[0];
            let dfg = input.dfg;
            let ideal_dfg = super::super::brdf::lut_sample_uv(&lut.pixels, input.uv.map(f64::from));
            let filtering_delta: [f64; 2] = std::array::from_fn(|i| dfg[i] - ideal_dfg[i]);
            let expected = indirect(
                diffuse,
                prefilter,
                dfg,
                base,
                f64::from(input.metallic),
                f64::from(input.intensity),
            );
            let observed = support::center(&actual);
            // 原half/FP32界逐项保留；硬件DFG过滤与理想插值之差没有加进容差。
            let quantization: [[f64; 3]; 3] = std::array::from_fn(|i| {
                let ess = ((0.04 * 0.5 + base[i] * 0.5) * dfg[0] + dfg[1]).clamp(0.0, 1.0);
                let sampler = capture::half_ulp(prefilter[i]) * 0.5 * ess
                    + capture::half_ulp(diffuse[i]) * 0.5 * (1.0 - ess) * base[i] * 0.5;
                let hdr = capture::half_ulp(observed[i] / 64.0) * 32.0;
                let fp32 = 64.0 * eps * (prefilter[i] + diffuse[i]).max(1e-6);
                [sampler, hdr, fp32]
            });
            let error: [f64; 3] = std::array::from_fn(|i| (observed[i] - expected[i]).abs());
            let bounds = quantization.map(|terms| terms.into_iter().sum::<f64>());
            let production_bits = std::array::from_fn(|i| {
                let offset = (32 * 64 + 32) * 8 + i * 2;
                actual
                    .hdr
                    .get(offset..offset + 2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
            });
            let fp32_domains =
                precision::report(&input, base, diffuse, prefilter, observed, production_bits);
            let domain_failures = fp32_domains.failures;
            let failed_axes: [bool; 3] = std::array::from_fn(|i| error[i] > bounds[i]);
            let physics = reference::report(
                &raw,
                reference::ReferenceInput {
                    normal: oracle::unit(normal),
                    view: oracle::unit(view),
                    reflection: oracle::unit(reflection.map(f64::from)),
                    roughness: f64::from(input.roughness),
                    base,
                    metallic: f64::from(input.metallic),
                },
            );
            let report = serde_json::json!({
                "group":"F","inputs":input_report,"source_size":4096,"source_cube":1024,"prefilter_size":256,
                "gpu_diffuse_half_probe":diffuse,"gpu_prefilter_half_probe":prefilter,
                "actual_gpu_DFG_filtering":dfg,"ideal_cpu_bilinear_at_actual_UV":ideal_dfg,
                "gpu_minus_ideal_filtering":filtering_delta,"filtering_delta_not_in_algebra_tolerance":true,
                "FS_expected_using_actual_cook_and_filter":expected,"FS_observed":observed,
                "FS_abs_error":error,"original_sampler_half_HDR_half_FP32_terms":quantization,
                "FS_unchanged_original_bound":bounds,"independent_original_HDR_reference":physics,
                "fp32_domain_observations":fp32_domains.report,"original_gate_failed_axes":failed_axes,
                "original_gate_contract":"LEGACY_UNGUARANTEED_RNE_ASSUMPTION",
                "strict_domain_failures":domain_failures,"acceptance":if domain_failures.is_empty(){"PASS"}else{"FAIL"},
                "full_BRDF_equivalence":"NOT_CLAIMED",
            });
            // 每个点先保存完整报告；失败不丢前面的误差、过滤与参考收敛证据。
            support::save_report(&format!("{label}-report"), report.clone());
            reports.push(report);
            strict_domain_failures.extend(
                domain_failures
                    .iter()
                    .map(|failure| format!("{label} {failure}")),
            );
            for i in 0..3 {
                if failed_axes[i] {
                    original_gate_failures.push(format!(
                        "{label} axis{i} abs={} original_bound={}",
                        error[i], bounds[i]
                    ));
                }
            }
        }
    }
    support::save_report(
        "e36-F-split-sum-errors",
        serde_json::json!({
            "group":"F","cases":reports,"quality_full_BRDF_equivalence":"NOT_CLAIMED",
            "original_gate_failures":original_gate_failures,"strict_input_failures":strict_input_failures,
            "original_gate_contract":"LEGACY_UNGUARANTEED_RNE_ASSUMPTION",
            "strict_domain_failures":strict_domain_failures,
            "current_acceptance_contract":"FP32_64EPS_EXACT_SCALE_NORMAL_NATIVE_BIT_INTERVAL",
        }),
    );
    // 全20点先保存；旧RNE假设失败完整保留，新验收强制三个独立分域合同。
    assert!(
        strict_input_failures.is_empty() && strict_domain_failures.is_empty(),
        "F分域失败={strict_domain_failures:?}；实际输入失败={strict_input_failures:?}；旧RNE假设失败={original_gate_failures:?}"
    );
}
