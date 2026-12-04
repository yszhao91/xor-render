use super::*;

#[test]
#[ignore = "真实GPU：作者程序热候选、原PSO限额、native失败保旧、旧编码提交/取消/最后退款"]
fn e90_author_program_updates_preserve_encoded_readers_and_fail_atomically() {
    let context = base::context(false);
    let (a, ra, assets) = fixture::sources(0.25, [2., 1., 0.5]);
    let (b, rb, _) = fixture::sources(0.5, [0.5, 2., 1.]);
    let (c, rc, _) = fixture::sources(0.75, [1., 0.5, 2.]);
    // 先由真实同场Owner计量一次；P含原公共程序，Q仅本程序实际Main/Surface费用。
    let mut probe = fixture::renderer(&context, 0, SceneMsaaMode::Disabled, 128, &a, &assets);
    fixture::draw(&mut probe, &context, &a, "e90-measured-a");
    let p = probe.diagnostics().scene_programs.prepared_pipelines;
    let probe_counter = probe.scene.pipelines.author_programs.counter.clone();
    let q = probe_counter.live();
    let main_pipelines = probe
        .scene
        .pipelines
        .author_programs
        .test_owners()
        .iter()
        .map(|o| o.pipeline_count())
        .sum::<u32>();
    assert!(q > main_pipelines && main_pipelines > 0);
    drop(probe);
    assert_eq!(probe_counter.live(), 0);
    let limit = p.checked_add(q.checked_mul(2).unwrap()).unwrap() - 1;
    let mut renderer = fixture::renderer(&context, 0, SceneMsaaMode::Disabled, limit, &a, &assets);
    assert_eq!(
        renderer.scene.pipelines.environment_flavor,
        super::super::super::environment::EnvironmentPipelineFlavor::FullBindings
    );
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let pending_a = capture::encode(&mut renderer, &context, &fixture::requests(&a)).unwrap();
    let da = fixture::digest(&renderer).unwrap();
    let old = renderer.scene.pipelines.author_programs.test_owners();
    assert_eq!(
        old.iter().map(|o| o.pipeline_count()).sum::<u32>(),
        main_pipelines
    );
    let weak = Arc::downgrade(&old[0]);
    drop(old);
    assert_eq!(
        counter.live(),
        q,
        "Main/Surface仅按实际slot和role各收费一次"
    );
    renderer.set_scene(&b);
    let pending_b = capture::encode(&mut renderer, &context, &fixture::requests(&b)).unwrap();
    let db = fixture::digest(&renderer).unwrap();
    assert_ne!(da, db);
    assert_eq!(counter.live(), 2 * q);
    assert!(weak.upgrade().is_some());
    let parameters = renderer.scene.mesh.material_parameters.clone();
    renderer.set_scene(&c);
    let rejected = capture::encode(&mut renderer, &context, &fixture::requests(&c));
    fact(
        "e90-live-program-quota-rejection",
        serde_json::json!({"error":format!("{:?}",rejected.as_ref().err()),"live":counter.live(),"installed":fixture::digest(&renderer),"old":[da,db],"measured_prepared":p,"measured_author_pipelines":q,"limit":limit}),
    );
    assert!(matches!(
        rejected,
        Err(crate::canvas_wgpu::CanvasRenderError::SceneProgramBudgetExceeded {
            prepared_pipelines,requested_pipelines,max_pipelines
        }) if max_pipelines==limit && prepared_pipelines.checked_add(requested_pipelines)==Some(limit+1)
    ));
    assert_eq!(fixture::digest(&renderer), Some(db));
    assert_eq!(renderer.scene.mesh.material_parameters, parameters);
    assert_eq!(counter.live(), 2 * q);
    let oa = capture::submit(pending_a, &context, "e90-held-a");
    let ob = capture::submit(pending_b, &context, "e90-held-b");
    capture::equal_surface(
        &oa,
        &fixture::reference(
            &context,
            &ra,
            &assets,
            SceneMsaaMode::Disabled,
            "e90-held-a-reference",
        ),
    );
    capture::equal_surface(
        &ob,
        &fixture::reference(
            &context,
            &rb,
            &assets,
            SceneMsaaMode::Disabled,
            "e90-held-b-reference",
        ),
    );
    let oc = fixture::draw(&mut renderer, &context, &c, "e90-after-retirement-c");
    capture::equal_surface(
        &oc,
        &fixture::reference(
            &context,
            &rc,
            &assets,
            SceneMsaaMode::Disabled,
            "e90-after-retirement-c-reference",
        ),
    );
    assert!(
        weak.upgrade().is_none(),
        "实际完成且下一帧退役后旧owner退款"
    );
    let dc = fixture::digest(&renderer);
    let parameters = renderer.scene.mesh.material_parameters.clone();
    let (d, rd, _) = fixture::sources(0.125, [0.5, 1., 2.]);
    renderer.set_scene(&d);
    renderer.scene.test_fail_program_preparation = true;
    let failed = capture::encode(&mut renderer, &context, &fixture::requests(&d));
    fact(
        "e90-native-program-failure",
        serde_json::json!({"error":format!("{:?}",failed.as_ref().err()),"live":counter.live(),"installed":fixture::digest(&renderer)}),
    );
    assert!(matches!(
        failed,
        Err(crate::canvas_wgpu::CanvasRenderError::ProgramPreparationFailed { .. })
    ));
    assert_eq!(fixture::digest(&renderer), dc);
    assert_eq!(renderer.scene.mesh.material_parameters, parameters);
    assert_eq!(counter.live(), q);
    let no_render = capture::encode(&mut renderer, &context, &[]).unwrap();
    drop(no_render);
    assert_eq!(fixture::digest(&renderer), dc);
    assert_eq!(
        renderer
            .diagnostics()
            .scene_programs
            .frame_created_pipelines,
        0
    );
    let cancelled = capture::encode(&mut renderer, &context, &fixture::requests(&d)).unwrap();
    drop(cancelled);
    let recovered = fixture::draw(&mut renderer, &context, &d, "e90-cancel-recovered");
    capture::equal_surface(
        &recovered,
        &fixture::reference(
            &context,
            &rd,
            &assets,
            SceneMsaaMode::Disabled,
            "e90-cancel-recovered-reference",
        ),
    );
    let last = capture::encode(&mut renderer, &context, &fixture::requests(&d)).unwrap();
    drop(renderer);
    assert!(counter.live() > 0, "旧编码是真实PSO读者");
    capture::submit(last, &context, "e90-renderer-drop-held-command");
    assert_eq!(counter.live(), 0, "最后GPU完成后原作者程序数量票据全部退款");
}
