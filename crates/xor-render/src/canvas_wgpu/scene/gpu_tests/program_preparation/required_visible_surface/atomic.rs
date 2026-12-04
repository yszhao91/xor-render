//! 同checked内真实验证失败及最后准入拒绝均不得发布；故障钩不代表全局取号器耗尽。
use super::*;

#[test]
#[ignore = "真实GPU：required候选WGSL失败，normal/recovery保旧Owner与原已编码图"]
fn gpu_required_visible_surface_failure_preserves_old_publication() {
    failed(false, false);
}

#[test]
#[ignore = "真实GPU：最终准入typed故障在normal/recovery丢候选，原已编码旧图仍可提交"]
fn gpu_required_visible_surface_final_identity_rejection_preserves_old_publication() {
    failed(true, false);
}

#[test]
#[ignore = "真实GPU：Visible已存在槽时晚到缺槽WGSL失败保留旧句柄与已编码旧帧"]
fn gpu_required_visible_surface_late_slot_failure_preserves_old_publication() {
    failed(false, true);
}

#[test]
#[ignore = "真实GPU：Visible晚到缺槽最终identity拒绝，重试只补缺槽"]
fn gpu_required_visible_surface_late_slot_identity_rejection_preserves_old_publication() {
    failed(true, true);
}

fn failed(identity: bool, partial: bool) {
    let ctx = fixture::context(false);
    let (full_source, assets) = fixture::input();
    let mut source = full_source.clone();
    if partial {
        source.objects.truncate(1);
    }
    for recovery in [false, true] {
        let label =
            format!("required-atomic-identity{identity}-recovery{recovery}-partial{partial}");
        let config = fixture::config(SceneMsaaMode::Disabled, 0);
        let mut renderer = fixture::renderer(&ctx, &source, &assets, config, false);
        let baseline = fixture::draw(&mut renderer, &ctx, partial);
        let old_handles = observation::handles(&renderer);
        assert_eq!(old_handles.len(), usize::from(partial));
        super::super::fixture::settle(&mut renderer, &ctx);
        let old_pending = fixture::encode(&mut renderer, &ctx, partial).unwrap();
        if recovery {
            // old_pending 自己仍持编码器/lease；先用后帧真实完成回调退役池中旧记录。
            let completed = fixture::draw(&mut renderer, &ctx, partial);
            fixture::equal(
                &format!("{label}-completed-before-cancel"),
                &completed,
                &baseline,
            );
            super::super::fixture::settle(&mut renderer, &ctx);
            assert_eq!(renderer.upload_pool.resource_snapshot().pending_frames, 0);
            // 池内只留下本帧并真正Drop；不能把[未提交旧帧,取消新帧]当作全取消。
            let canceled = fixture::encode(&mut renderer, &ctx, partial).unwrap();
            let encoded = renderer.upload_pool.resource_snapshot();
            assert_eq!(encoded.pending_frames, 1);
            assert_eq!(encoded.encoded_or_submitted_unfinished, 1);
            drop(canceled);
            assert!(renderer.upload_pool.scene_recovery_pending());
            // 先由原begin退役取消日志并锁存恢复，Frozen不冻结待正常退役的瞬态计数。
            // 空FrameUploads直接Drop，不acknowledge恢复，也不finish新帧。
            super::super::fixture::settle(&mut renderer, &ctx);
            assert_eq!(renderer.upload_pool.resource_snapshot().pending_frames, 0);
            assert!(renderer.upload_pool.scene_recovery_pending());
        }
        let mut changed = source.clone();
        changed.objects[0].position[0] += 0.02;
        if partial {
            changed.objects.push(full_source.objects[3].clone());
        }
        renderer.set_scene(&changed);
        let frozen = observation::Frozen::new(&renderer);
        if identity {
            renderer.scene.test_fail_program_identity = true;
        } else {
            renderer.scene.test_fail_program_preparation = true;
        }
        let error = fixture::encode(&mut renderer, &ctx, true)
            .err()
            .expect("必须先拒绝本次候选，再保持原发布");
        if identity {
            assert!(matches!(
                error,
                CanvasRenderError::SceneIdentityScopeExhausted
            ));
            assert!(!renderer.scene.test_fail_program_identity);
        } else {
            assert!(matches!(
                error,
                CanvasRenderError::ProgramPreparationFailed { .. }
            ));
            assert!(!renderer.scene.test_fail_program_preparation);
        }
        frozen.unchanged(&renderer);
        fixture::equal(
            &format!("{label}-old-pending"),
            &old_pending.submit(&ctx),
            &baseline,
        );
        f::json(
            &format!("{label}-rejected"),
            serde_json::json!({
                "error":error.to_string(), "recovery":recovery, "diagnostics":renderer.diagnostics(),
                "source":"原checked的无效WGSL/每Renderer一次最终准入typed故障",
                "boundary":"未改全局NEXT_SCOPE；不证明真实全局identity耗尽"
            }),
        );
        let retried = fixture::draw(&mut renderer, &ctx, true);
        fixture::non_cad_surface(&retried);
        let handles = observation::handles(&renderer);
        assert_eq!(handles.len(), if partial { 2 } else { 4 });
        assert!(old_handles.iter().all(|old| handles.contains(old)));
        observation::published(&renderer, handles.len(), if partial { 1 } else { 4 });
        assert_eq!(
            observation::count(&renderer, "required_visible_creation_attempts"),
            if partial { 3 } else { 2 }
        );
        assert_eq!(renderer.diagnostics().scene_programs.prepared_pipelines, 0);
        let mut reference_config = config;
        reference_config.gpu_visibility = false;
        let mut reference =
            data_layers::fixture::renderer(&ctx, &changed, &assets, reference_config);
        let reference = fixture::draw(&mut reference, &ctx, true);
        fixture::equal(&format!("{label}-retry"), &retried, &reference);
        fixture::save(&format!("{label}-retry"), &ctx, &renderer, &retried);
    }
}

#[test]
#[ignore = "真实GPU：required独立额度，Blend optional原4/Legacy8差一额拒绝不发布"]
fn gpu_required_visible_surface_does_not_consume_optional_budget() {
    for legacy in [false, true] {
        let ctx = fixture::context(legacy);
        let (source, assets) = fixture::input();
        let optional = if legacy { 8 } else { 4 };
        let config = fixture::config(SceneMsaaMode::Disabled, optional - 1);
        let mut renderer = fixture::renderer(&ctx, &source, &assets, config, legacy);
        let baseline = fixture::draw(&mut renderer, &ctx, false);
        super::super::fixture::settle(&mut renderer, &ctx);
        let old_pending = fixture::encode(&mut renderer, &ctx, false).unwrap();
        let mut blend = source.clone();
        let surface = &mut blend.objects[0].material.inline_surface;
        surface.alpha_mode = RenderAlphaMode::Blend;
        surface.base_color[3] = 0.5;
        renderer.set_scene(&blend);
        let frozen = observation::Frozen::new(&renderer);
        renderer.scene.test_fail_program_preparation = true;
        let error = fixture::encode(&mut renderer, &ctx, true)
            .err()
            .expect("optional必须独立早拒绝");
        assert!(
            matches!(error, CanvasRenderError::SceneProgramBudgetExceeded {
            prepared_pipelines: 0, requested_pipelines, max_pipelines,
        } if requested_pipelines == optional && max_pipelines == optional - 1)
        );
        frozen.unchanged(&renderer);
        assert!(
            renderer.scene.test_fail_program_preparation,
            "原预算早拒绝必须先于checked故障消费"
        );
        renderer.scene.test_fail_program_preparation = false;
        fixture::equal(
            &format!("required-budget-legacy{legacy}-old"),
            &old_pending.submit(&ctx),
            &baseline,
        );
        renderer.set_scene(&source);
        let image = fixture::draw(&mut renderer, &ctx, true);
        fixture::non_cad_surface(&image);
        assert_eq!(observation::handles(&renderer).len(), optional as usize);
        assert_eq!(renderer.diagnostics().scene_programs.prepared_pipelines, 0);
        fixture::save(
            &format!("required-budget-legacy{legacy}-retry"),
            &ctx,
            &renderer,
            &image,
        );
        let required = observation::handles(&renderer);
        super::super::fixture::settle(&mut renderer, &ctx);
        // 和原预算合同一样，仅测试私有配置抬到optional准确边界，不更改产品配置API。
        renderer.scene.config.scene_optional_pipeline_limit = optional;
        renderer.set_scene(&blend);
        let blended = fixture::draw(&mut renderer, &ctx, true);
        assert_eq!(required, observation::handles(&renderer));
        assert_eq!(
            renderer.diagnostics().scene_programs.prepared_pipelines,
            optional
        );
        assert_eq!(
            renderer
                .diagnostics()
                .scene_programs
                .frame_created_pipelines,
            optional
        );
        let mut direct = config;
        direct.gpu_visibility = false;
        direct.scene_optional_pipeline_limit = optional;
        let mut reference = data_layers::fixture::renderer(&ctx, &blend, &assets, direct);
        let reference = fixture::draw(&mut reference, &ctx, true);
        fixture::equal(
            &format!("required-budget-legacy{legacy}-blend"),
            &blended,
            &reference,
        );
        fixture::save(
            &format!("required-budget-legacy{legacy}-blend"),
            &ctx,
            &renderer,
            &blended,
        );
    }
}
