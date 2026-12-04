//! 同一原Scene+混合视图：Post只改Game，CAD保持实际Copy直通。
use super::*;
pub(super) fn run(
    context: &Arc<xor_gpu::GpuContext>,
    p: &project::Project,
    samples: SceneMsaaMode,
) {
    let label = if samples == SceneMsaaMode::Msaa4x {
        "msaa4"
    } else {
        "single"
    };
    let mut base = fixture::renderer(
        context,
        p,
        samples,
        TemporalAaMode::Disabled,
        false,
        false,
        false,
    );
    let old_game = capture::run(
        &mut base,
        context,
        p,
        &format!("{label}-base-game"),
        true,
        0,
    );
    assert!(fixture::post_work(&base).is_none());
    assert_eq!(base.scene.compute_test_live_programs(), 0);
    assert!(base.scene.author_post.output_allocation().is_none());
    let old_cad = capture::run(&mut base, context, p, &format!("{label}-base-cad"), true, 1);
    let mut actual = fixture::renderer(
        context,
        p,
        samples,
        TemporalAaMode::Disabled,
        false,
        true,
        false,
    );
    let game = capture::run(
        &mut actual,
        context,
        p,
        &format!("{label}-post-game"),
        true,
        0,
    );
    let values = oracle::depth_scale(&old_game, &game);
    assert_eq!(actual.scene.compute_test_live_programs(), 1);
    let cad = capture::run(
        &mut actual,
        context,
        p,
        &format!("{label}-post-cad"),
        true,
        1,
    );
    oracle::equal(&old_cad, &cad);
    fixture::set_post(&mut actual, p, false, false);
    let disabled = capture::run(
        &mut actual,
        context,
        p,
        &format!("{label}-disabled"),
        true,
        0,
    );
    oracle::equal(&old_game, &disabled);
    assert!(fixture::post_work(&actual).is_none());
    assert!(actual.scene.author_post.output_allocation().is_none());
    drop((game, cad));
    fixture::settle(&mut actual, context);
    assert_eq!(actual.scene.compute_test_live_programs(), 0);
    // 引用有效但只有CAD时不能新增Post PSO/目标/copy；使用真正Cad请求，不用空Scene假替代。
    let mut only = fixture::renderer(
        context,
        p,
        samples,
        TemporalAaMode::Disabled,
        false,
        true,
        false,
    );
    let mut requests = fixture::requests(&only, true);
    requests.remove(0);
    let only_cad = capture::encode(&mut only, context, &requests, 0)
        .unwrap()
        .submit(context, p, &format!("{label}-cad-only"));
    oracle::equal(&old_cad, &only_cad);
    assert!(fixture::post_work(&only).is_none());
    assert_eq!(only.scene.compute_test_live_programs(), 0);
    assert!(only.scene.author_post.output_allocation().is_none());
    // 空视图仍经原tracked入口；使用Capture已付费的宿主SDR view，不创建第二附件。
    let before_empty = fixture::pool(&only);
    let output = capture::plan(&only, context, &requests, 0);
    let mut frame = context.create_frame_encoder(Some("P2 actual no views"));
    only.render_frame(
        &mut frame,
        WgpuCanvasAttachments {
            color_view: output.output_view(),
            resolve_target: None,
            format: FORMAT,
            width: fixture::EXTENT[0],
            height: fixture::EXTENT[1],
            sample_count: 1,
        },
        &[],
    )
    .unwrap();
    context.submit_frame(frame.finish()).unwrap();
    super::super::fixture::wait(context, None);
    assert_eq!(only.scene.compute_test_live_programs(), 0);
    assert!(only.scene.author_post.output_allocation().is_none());
    assert_eq!(fixture::pool(&only), before_empty);
    drop(output);
    // CAD旁路不能吞未知根/错域，原场景验证在任何GPU创建前明确拒绝。
    let (mut invalid, assets) = fixture::scene(p, true, false);
    invalid.environment.post_process_material = Some(p.surface.key.clone());
    assert!(crate::production::validate_render_scene_assets(&invalid, &assets).is_err());
    only.set_scene(&invalid);
    let before_invalid = fixture::pool(&only);
    let expected = match capture::encode(&mut only, context, &requests, 0) {
        Err(e) => e,
        Ok(_) => panic!("只有CAD仍须拒绝Surface误绑Post"),
    };
    assert!(expected.to_string().contains("PostProcess"));
    assert_eq!(fixture::pool(&only), before_invalid);
    assert_eq!(only.scene.compute_test_live_programs(), 0);
    p.record(&format!("{label}-views"),json!({"language":p.language,"samples":format!("{samples:?}"),"independent_depth_scale":values,"cad_equal":true,"none_post_live":actual.scene.compute_test_live_programs(),"cad_only_post_live":only.scene.compute_test_live_programs(),"copy_payload_bytes":8*u64::from(fixture::EXTENT[0])*u64::from(fixture::EXTENT[1]),"normal_project_acceptance":false}));
}
