//! 同一摘要在Opaque/HardCutoff和caster资格间切换；AreaHash非法组合保旧图。
use super::*;

fn all_clear(renderer: &WgpuCanvasRenderer, ctx: &Arc<GpuContext>, label: &str) -> bool {
    fixture::depth(renderer, ctx, label)
        .iter()
        .flatten()
        .all(|value| *value == 1.0)
}
#[test]
#[ignore = "真实GPU：作者影子资格动态切换、移除再加、无光源和联合预算拒绝"]
fn author_hard_mask_shadow_membership_light_changes_and_budget_rollback() {
    let ctx = super::super::super::data_layers::fixture::context(false);
    let (source, mut assets) = fixture::actual(Some("0.0"), false);
    let mut actual = f::renderer(&ctx, &source, &assets, false, 128 << 20);
    let counter = actual.scene.pipelines.author_programs.counter.clone();
    for (index, mode, coverage, clear, slots) in [
        (
            0,
            RenderAlphaMode::Opaque,
            xor_asset::MaterialMaskCoverage::HardCutoff,
            false,
            0,
        ),
        (
            2,
            RenderAlphaMode::Mask,
            xor_asset::MaterialMaskCoverage::HardCutoff,
            true,
            2,
        ),
    ] {
        assets.materials[0].surface.alpha_mode = mode;
        assets.materials[0].surface.mask_coverage = coverage;
        // 同revision必须仍重投影冷caster资格；程序摘要保持不变。
        actual.set_assets(&assets);
        f::draw(&mut actual, &ctx);
        assert_eq!(
            actual
                .scene
                .pipelines
                .author_programs
                .test_shadow_family_count(),
            slots
        );
        assert_eq!(
            all_clear(&actual, &ctx, &format!("author-local-membership-{index}")),
            clear
        );
        if index == 0 {
            let before = fixture::depth(&actual, &ctx, "author-local-area-rejection-before");
            let paid = counter.live();
            let mut unsupported = assets.clone();
            unsupported.materials[0].surface.alpha_mode = RenderAlphaMode::Mask;
            unsupported.materials[0].surface.mask_coverage =
                xor_asset::MaterialMaskCoverage::AreaHash;
            let error = validate_render_scene_assets(&source, &unsupported).unwrap_err();
            assert!(
                error.to_string().contains("无自定义图"),
                "必须命中原共同资格：{error}"
            );
            actual.set_assets(&unsupported);
            let failed = f::encode(
                &mut actual,
                &ctx,
                &[super::super::super::target_budget::support::request(
                    f::EXTENT,
                )],
            );
            let observed = failed.as_ref().err();
            super::super::super::image::save("author-local-area-expected-rejection", "json",
                &serde_json::to_vec_pretty(&serde_json::json!({"error":format!("{observed:?}"),
                    "expected": "InvalidTextureMipProvenance: 面积AlphaHash首批只支持无自定义图的静态UV0 Mask基础PBR"})).unwrap());
            assert!(
                matches!(observed, Some(CanvasRenderError::InvalidTextureMipProvenance { reason, .. })
                if reason == "面积AlphaHash首批只支持无自定义图的静态UV0 Mask基础PBR"),
                "直接GPU入口必须命中原共同资格，不能接受未知拒绝：{observed:?}"
            );
            assert_eq!(
                fixture::depth(&actual, &ctx, "author-local-area-rejection-after"),
                before,
                "非法覆盖组合必须保留实际旧atlas"
            );
            assert_eq!(counter.live(), paid);
            actual.set_assets(&assets);
            f::draw(&mut actual, &ctx);
        }
    }
    // 独立同配置冷Renderer确定本次合法闭包的精确成本，不沿切换历史猜额度。
    let mut cold = f::renderer(&ctx, &source, &assets, false, 128 << 20);
    f::draw(&mut cold, &ctx);
    let full_count = cold.diagnostics().scene_programs.prepared_pipelines;
    let mut config = cold.scene.config;
    f::settle(&mut cold, &ctx);
    drop(cold);
    config.scene_optional_pipeline_limit = full_count - 1;
    let mut rejected = WgpuCanvasRenderer::try_with_context(&ctx, FORMAT, 1, config).unwrap();
    rejected.set_gizmo_mode(CanvasGizmoMode::Hidden);
    rejected.set_display_style(CanvasDisplayStyle::Shaded);
    rejected.set_assets(&assets);
    rejected.set_scene(&source);
    let rejection = f::encode(
        &mut rejected,
        &ctx,
        &[super::super::super::target_budget::support::request(
            f::EXTENT,
        )],
    );
    let rejected_error = rejection.as_ref().err();
    super::super::super::image::save(
        "author-local-pipeline-expected-rejection",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({"error":format!("{rejected_error:?}"),
            "cold_required":full_count,"limit":config.scene_optional_pipeline_limit}))
        .unwrap(),
    );
    assert!(
        matches!(rejected_error, Some(CanvasRenderError::SceneProgramBudgetExceeded {
        prepared_pipelines, requested_pipelines, max_pipelines,
    }) if *max_pipelines == config.scene_optional_pipeline_limit
        && prepared_pipelines.checked_add(*requested_pipelines) == Some(full_count)),
        "必须精确拒绝同配置冷首帧的联合PSO成本，实际错误：{rejected_error:?}"
    );
    assert_eq!(rejected.scene.pipelines.author_programs.counter.live(), 0);
    assert_eq!(
        rejected
            .scene
            .pipelines
            .author_programs
            .test_shadow_family_count(),
        0
    );
    drop(rejected);

    let live = counter.live();
    let catalog = actual
        .scene
        .mesh
        .author_programs
        .as_ref()
        .unwrap()
        .directory
        .digest();
    let mut changed = source.clone();
    // 继续作为真实可见几何保留同程序目录，单独改变投射资格。
    // 唯一隐藏caster彻底退场会撤销目录，另在下段验证该冷重建合同。
    changed.objects[1].visible = true;
    changed.objects[1].cast_shadows = false;
    actual.set_scene(&changed);
    f::draw(&mut actual, &ctx);
    assert_eq!(
        actual
            .scene
            .mesh
            .author_programs
            .as_ref()
            .unwrap()
            .directory
            .digest(),
        catalog,
        "非投射对象仍须真实保留同一程序目录"
    );
    assert!(all_clear(
        &actual,
        &ctx,
        "author-local-membership-not-caster"
    ));
    actual.set_scene(&source);
    f::draw(&mut actual, &ctx);
    assert_eq!(
        actual.diagnostics().scene_programs.frame_created_pipelines,
        0
    );
    assert_eq!(counter.live(), live);
    assert!(all_clear(
        &actual,
        &ctx,
        "author-local-membership-caster-restored"
    ));

    changed = source.clone();
    changed.objects.truncate(1);
    actual.set_scene(&changed);
    f::draw(&mut actual, &ctx);
    f::settle(&mut actual, &ctx);
    assert_eq!(
        actual
            .scene
            .pipelines
            .author_programs
            .test_shadow_family_count(),
        0
    );
    assert_eq!(counter.live(), 0);
    actual.set_scene(&source);
    f::draw(&mut actual, &ctx);
    assert!(actual.diagnostics().scene_programs.frame_created_pipelines > 0);
    assert_eq!(
        actual
            .scene
            .pipelines
            .author_programs
            .test_shadow_family_count(),
        2
    );
    assert!(all_clear(
        &actual,
        &ctx,
        "author-local-membership-restored-directory"
    ));

    let mut no_lights = source.clone();
    no_lights
        .lights
        .iter_mut()
        .for_each(|light| light.enabled = false);
    let mut fresh = f::renderer(&ctx, &no_lights, &assets, false, 128 << 20);
    f::draw(&mut fresh, &ctx);
    assert_eq!(
        fresh
            .scene
            .pipelines
            .author_programs
            .test_shadow_family_count(),
        0
    );
    fresh.set_scene(&source);
    f::draw(&mut fresh, &ctx);
    assert_eq!(
        fresh
            .scene
            .pipelines
            .author_programs
            .test_shadow_family_count(),
        2
    );
    assert!(all_clear(
        &fresh,
        &ctx,
        "author-local-membership-lights-enabled"
    ));
    super::super::super::image::save(
        "author-local-membership-facts",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
        "opaque_slots":0,"area_with_author_program_expected_rejection":true,"hard_mask_slots":2,"same_revision":1,
            "prepared_pipelines":full_count,"rejected_limit":config.scene_optional_pipeline_limit,
            "rejection_before_shadow_owner":true,"remove_directory_refund":true,"no_light_slots":0,
        }))
        .unwrap(),
    );
}
