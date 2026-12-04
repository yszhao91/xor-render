//! 原 direct reference 与真实 normal/recovery 图像；同体在 eager 基线也应正常执行。
use super::*;

#[test]
#[ignore = "真实GPU：mixed/late visible表面与direct原参考RGBA/HDR一致，取消后recovery同图"]
fn gpu_required_visible_surface_normal_and_recovery_match_reference() {
    for legacy in [false, true] {
        let ctx = fixture::context(legacy);
        let (source, assets) = fixture::input();
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            let label = format!("required-images-legacy{legacy}-{samples:?}");
            let config = fixture::config(samples, 128);
            let mut actual = fixture::renderer(&ctx, &source, &assets, config, legacy);
            let mut direct_config = config;
            direct_config.gpu_visibility = false;
            let mut reference =
                data_layers::fixture::renderer(&ctx, &source, &assets, direct_config);
            let cad = fixture::draw(&mut actual, &ctx, false);
            let expected = fixture::draw(&mut reference, &ctx, false);
            fixture::equal(&format!("{label}-cad"), &cad, &expected);
            super::super::fixture::settle(&mut actual, &ctx);
            // 丢原生产Pending进入既有全取消恢复，不直接改恢复标志或图像。
            drop(fixture::encode(&mut actual, &ctx, false).unwrap());
            assert!(actual.upload_pool.scene_recovery_pending());
            let recovered = fixture::draw(&mut actual, &ctx, true);
            fixture::non_cad_surface(&recovered);
            assert!(!actual.upload_pool.scene_recovery_pending());
            assert!(actual.diagnostics().work.indirect_indexed_draw_calls > 0);
            let expected = fixture::draw(&mut reference, &ctx, true);
            fixture::equal(&format!("{label}-recovery"), &recovered, &expected);
            fixture::save(
                &format!("{label}-recovery-owner-actual"),
                &ctx,
                &actual,
                &recovered,
            );
            fixture::save(
                &format!("{label}-recovery-owner-reference"),
                &ctx,
                &reference,
                &expected,
            );
            let handles = observation::handles(&actual);
            assert_eq!(handles.len(), if legacy { 8 } else { 4 });
            super::super::fixture::settle(&mut actual, &ctx);
            let warm = fixture::draw(&mut actual, &ctx, true);
            assert_eq!(handles, observation::handles(&actual));
            fixture::equal(&format!("{label}-warm"), &warm, &recovered);
        }
    }
}
