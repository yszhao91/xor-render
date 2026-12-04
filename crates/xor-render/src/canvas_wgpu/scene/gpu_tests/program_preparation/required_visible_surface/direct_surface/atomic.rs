//! 原故障/旧Pending/取消恢复链：Direct新低槽与Visible同批失败不能污染旧发布。
use super::*;
#[test]
#[ignore = "真实GPU：Direct+Visible WGSL候选失败normal/recovery保旧并重试出图"]
fn gpu_required_direct_surface_failure_preserves_old_publication_and_retry() {
    failed(false);
}
#[test]
#[ignore = "真实GPU：Direct+Visible最后identity typed故障normal/recovery保旧encoded帧"]
fn gpu_required_direct_surface_final_identity_preserves_old_publication_and_retry() {
    failed(true);
}

fn failed(identity: bool) {
    let ctx = visible_fixture::context(false);
    for recovery in [false, true] {
        let label = format!("direct-atomic-identity{identity}-recovery{recovery}");
        let (mut source, assets) = fixture::source(3);
        let mut actual = fixture::renderer(
            &ctx,
            &source,
            &assets,
            SceneMsaaMode::Disabled,
            true,
            0,
            false,
        );
        let baseline = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
        observation::published(&actual, 8, 8, false);
        fixture::settle(&mut actual, &ctx);
        let old_pending =
            fixture::encode(&mut actual, &ctx, &[RenderCanvasProfile::Cad], true).unwrap();
        if recovery {
            // 沿已验R3：后帧真完成退役池内旧state0，old_pending编码器自身仍保lease。
            let completed = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
            fixture::equal(&format!("{label}-completed"), &completed, &baseline);
            fixture::settle(&mut actual, &ctx);
            assert_eq!(actual.upload_pool.resource_snapshot().pending_frames, 0);
            let canceled =
                fixture::encode(&mut actual, &ctx, &[RenderCanvasProfile::Cad], true).unwrap();
            let pending = actual.upload_pool.resource_snapshot();
            assert_eq!(pending.pending_frames, 1);
            assert_eq!(pending.encoded_or_submitted_unfinished, 1);
            drop(canceled);
            assert!(actual.upload_pool.scene_recovery_pending());
            fixture::settle(&mut actual, &ctx);
            assert_eq!(actual.upload_pool.resource_snapshot().pending_frames, 0);
            assert!(actual.upload_pool.scene_recovery_pending());
        }
        let (low, _) = fixture::source(0);
        let mut object = low.objects[0].clone();
        object.id = "atomic-low".into();
        object.position[0] = 0.35;
        source.objects[0].position[0] = -0.35;
        source.objects.push(object);
        actual.set_scene(&source);
        let frozen = observation::Frozen::new(&actual);
        if identity {
            actual.scene.test_fail_program_identity = true;
        } else {
            actual.scene.test_fail_program_preparation = true;
        }
        let profiles = [
            RenderCanvasProfile::Cad,
            RenderCanvasProfile::Scene3D,
            RenderCanvasProfile::Game,
        ];
        let error = fixture::encode(&mut actual, &ctx, &profiles, true)
            .err()
            .expect("真正新候选必须失败");
        if identity {
            assert!(matches!(
                error,
                CanvasRenderError::SceneIdentityScopeExhausted
            ));
            assert!(!actual.scene.test_fail_program_identity);
        } else {
            assert!(matches!(
                error,
                CanvasRenderError::ProgramPreparationFailed { .. }
            ));
            assert!(!actual.scene.test_fail_program_preparation);
        }
        frozen.unchanged(&actual);
        fixture::equal(
            &format!("{label}-old-pending"),
            &old_pending.submit(&ctx),
            &baseline,
        );
        f::json(
            &format!("{label}-rejected"),
            serde_json::json!({"error":error.to_string(),"recovery":recovery,
            "scope":"每Renderer原故障注入；不是真实全局身份耗尽","diagnostics":actual.diagnostics()}),
        );
        let image = fixture::draw(&mut actual, &ctx, &profiles);
        observation::published(&actual, 9, 1, false);
        visible_observation::published(&actual, 2, 2);
        assert_eq!(
            observation::count(&actual, "required_direct_creation_attempts"),
            3
        );
        assert_eq!(
            observation::count(&actual, "required_direct_compilation_failures"),
            u64::from(!identity)
        );
        assert_eq!(
            visible_observation::count(&actual, "required_visible_creation_attempts"),
            2
        );
        assert!(!actual.upload_pool.scene_recovery_pending());
        visible_fixture::non_cad_surface(&image);
        let mut eager = fixture::renderer(
            &ctx,
            &source,
            &assets,
            SceneMsaaMode::Disabled,
            true,
            0,
            false,
        );
        fixture::fill_eager(&mut eager, &ctx, false);
        let expected = fixture::draw(&mut eager, &ctx, &profiles);
        fixture::equal(&format!("{label}-retry"), &image, &expected);
        fixture::save(&format!("{label}-retry"), &ctx, &actual, &image);
    }
}
