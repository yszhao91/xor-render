//! 冷/暖墙时分开；未变程序的真实Owner身份逐项记录，不由总PSO数推断复用。
use super::*;
use web_time::Instant;
#[derive(Clone)]
pub(super) struct Owner {
    pub(super) domain: u8,
    pub(super) family: usize,
    pub(super) raster: u8,
    pub(super) role: u8,
    pub(super) selected: Vec<[u8; 32]>,
    pub(super) identity: usize,
    pub(super) pipelines: u32,
    pub(super) held_directory: Vec<[u8; 32]>,
}
pub(super) fn owners(renderer: &WgpuCanvasRenderer) -> Vec<Owner> {
    renderer
        .scene
        .pipelines
        .author_programs
        .test_identified_owners()
        .into_iter()
        .map(|v| Owner {
            domain: v.domain,
            family: v.family,
            raster: v.raster,
            role: v.role,
            selected: v.selected,
            identity: Arc::as_ptr(&v.owner) as usize,
            pipelines: v.owner.pipeline_count(),
            held_directory: vec![v.owner.program().digest()],
        })
        .chain(
            renderer
                .scene
                .surface_outputs
                .test_author_owners()
                .into_iter()
                .map(|v| Owner {
                    domain: 3 + v.scope,
                    raster: v.raster,
                    role: if v.visible { 4 } else { 3 },
                    family: v.output_key * 256
                        + usize::from(v.resource_family) * 2
                        + usize::from(v.controlled),
                    selected: vec![v.program],
                    identity: Arc::as_ptr(&v.owner) as usize,
                    pipelines: v.owner.pipeline_count(),
                    held_directory: vec![v.owner.program().digest()],
                }),
        )
        .collect()
}
fn owner_facts(values: &[Owner]) -> serde_json::Value {
    serde_json::json!(values
        .iter()
        .map(|v| serde_json::json!({
            "domain":(["combined","control","specialized","surface","dynamic-surface","wind-surface"][v.domain as usize]),"family":v.family,"raster":v.raster,"role":v.role,
            "selected_digests":v.selected,"owner_directory_digests":v.held_directory,
            "owner_identity":format!("{:x}",v.identity),"pipeline_count":v.pipelines
        }))
        .collect::<Vec<_>>())
}
fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) -> (capture::Pending, u128) {
    let start = Instant::now();
    let result = capture::encode(
        renderer,
        context,
        &super::super::super::fixture::requests(scene),
    );
    if let Err(error) = &result {
        fact(
            &format!("{label}-error"),
            serde_json::json!({"error":format!("{error:?}")}),
        );
    }
    (result.unwrap(), start.elapsed().as_nanos())
}
fn reference(
    context: &Arc<xor_gpu::GpuContext>,
    f: &fixture::Fixture,
    scene: &CanvasSceneSnapshot,
    label: &str,
) -> capture::Capture {
    let mut renderer = fixture::renderer(context, f);
    renderer.set_scene(scene);
    super::super::super::fixture::draw(&mut renderer, context, scene, label)
}
pub(super) fn run(count: usize, attributes: bool) {
    let context = base::context(attributes);
    let scenario = std::env::var("XOR_XSL_CAPACITY_SCENARIO").unwrap_or_else(|_| "baseline".into());
    assert!(["baseline", "expanded"].contains(&scenario.as_str()));
    let expanded = scenario == "expanded";
    let f = fixture::input(count, expanded);
    let mut label = format!("typed-python-capacity-{count}-attributes{attributes}");
    if expanded {
        label.push_str("-expanded");
    }
    let start = Instant::now();
    let mut renderer = fixture::renderer(&context, &f);
    let renderer_initialization_ns = start.elapsed().as_nanos();
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let mut initial = f.actual.clone();
    let mut initial_reference = f.reference.clone();
    if count == 16 {
        initial.objects.truncate(15);
        initial_reference.objects.truncate(15);
    }
    renderer.set_scene(&initial);
    let (pending, cold_encode_ns) = encode(&mut renderer, &context, &initial, &label);
    let cold_diagnostics = renderer.diagnostics().clone();
    let before = owners(&renderer);
    let start = Instant::now();
    let observed = capture::submit(pending, &context, &format!("{label}-cold"));
    let cold_submit_readback_ns = start.elapsed().as_nanos();
    let expected = reference(
        &context,
        &f,
        &initial_reference,
        &format!("{label}-cold-builtin"),
    );
    capture::equal_surface(&observed, &expected);
    support::visible(&observed, initial.objects.len());
    assert_eq!(renderer.scene.pipelines.storage_instances, !attributes);
    assert!(
        renderer
            .scene
            .pipelines
            .author_programs
            .test_control_family_count()
            > 0
    );
    let (held, _) = encode(&mut renderer, &context, &initial, &label);
    renderer.set_scene(&f.actual);
    let (updated, increment_encode_ns) = encode(&mut renderer, &context, &f.actual, &label);
    let increment_diagnostics = renderer.diagnostics().clone();
    let after = owners(&renderer);
    assert!(after.iter().any(|v| v.domain == 1), "必须安装真实Control族");
    assert!(
        after.iter().any(|v| v.domain < 3 && v.family & 256 != 0),
        "必须安装真实Wind变体"
    );
    assert!(
        after.iter().any(|v| v.domain == 2),
        "必须保留真实扩展语义稀疏PSO"
    );
    // 同一参与者严格按编码顺序提交；旧读者仍保留原PSO与原参数。
    let old = capture::submit(held, &context, &format!("{label}-held-before-update"));
    capture::equal_surface(&old, &expected);
    let updated = capture::submit(updated, &context, &format!("{label}-increment"));
    let expected = reference(&context, &f, &f.reference, &format!("{label}-builtin"));
    capture::equal_surface(&updated, &expected);
    support::visible(&updated, count);
    let actual_count = renderer
        .scene
        .mesh
        .author_programs
        .as_ref()
        .unwrap()
        .directory
        .programs()
        .len();
    assert_eq!(
        actual_count, count,
        "必须同一Renderer安装全部实际程序，不可拆分/替换目录"
    );
    let digest = super::super::super::fixture::digest(&renderer);
    let mut warm = Vec::new();
    for frame in 0..8 {
        let (pending, encode_ns) = encode(&mut renderer, &context, &f.actual, &label);
        let diagnostic = renderer.diagnostics().clone();
        assert_eq!(diagnostic.scene_programs.frame_created_pipelines, 0);
        assert_eq!(super::super::super::fixture::digest(&renderer), digest);
        let start = Instant::now();
        let image = capture::submit(pending, &context, &format!("{label}-warm{frame}"));
        let submit_readback_ns = start.elapsed().as_nanos();
        capture::equal_surface(&image, &expected);
        warm.push(serde_json::json!({"frame":frame,"encode_cpu_ns":encode_ns,"submit_and_readback_cpu_ns":submit_readback_ns,"diagnostics":diagnostic}));
    }
    let changes=before.iter().map(|old| {
        let new=after.iter().find(|new|new.domain==old.domain && new.family==old.family && new.raster==old.raster && new.role==old.role && new.selected==old.selected);
        serde_json::json!({"domain":old.domain,"family":old.family,"raster":old.raster,"role":old.role,"selected_digests":old.selected,
            "same_selection_present":new.is_some(),"same_selection_owner_reused":new.map(|v|v.identity==old.identity),
            "old_owner":format!("{:x}",old.identity),"new_owner":new.map(|v|format!("{:x}",v.identity))})
    }).collect::<Vec<_>>();
    assert!(
        changes.iter().all(
            |v| v["same_selection_present"] == true && v["same_selection_owner_reused"] == true
        ),
        "新增一个程序不得重建任何未变Main或Surface/Wind/Control Owner: {changes:?}"
    );
    if expanded {
        assert!(renderer
            .scene
            .surface_outputs
            .test_author_passthrough()
            .contains(&f.programs[6].value.digest()));
    }
    let last = encode(&mut renderer, &context, &f.actual, &label).0;
    let live_before_drop = counter.live();
    drop(renderer);
    assert!(counter.live() > 0, "最后编码帧必须持有原Owner租约");
    let final_image = capture::submit(last, &context, &format!("{label}-renderer-dropped"));
    capture::equal_surface(&final_image, &expected);
    assert_eq!(counter.live(), 0, "最后真实编码读者完成后全部退款");
    fact(
        &format!("{label}-facts"),
        serde_json::json!({
            "count":count,"scenario":scenario,"attributes":attributes,"initial_count":initial.objects.len(),"same_renderer":true,
            "actual_programs":actual_count,"visible_ids":count,"fixed_layout":"8x8","wind_object":"capacity-object-7",
            "control_object":"control-actor","control_reference":"builtin red emissive, no TerrainWeights evaluation",
            "author_compilation_ns":f.compilation_ns,"renderer_initialization_ns":renderer_initialization_ns,
            "cold_encode_cpu_ns":cold_encode_ns,"cold_submit_and_readback_cpu_ns":cold_submit_readback_ns,
            "increment_encode_cpu_ns":increment_encode_ns,"cold_diagnostics":cold_diagnostics,"increment_diagnostics":increment_diagnostics,
            "owners_before":owner_facts(&before),"owners_after":owner_facts(&after),"unchanged_selection_identity":changes,
            "warm":warm,"live_before_drop":live_before_drop,"live_after_final_reader":counter.live(),
            "programs":f.programs.iter().enumerate().map(|(index,p)|serde_json::json!({"index":index,"language":p.language,
                "digest":p.value.digest(),"specialized":p.value.requires_specialization(),"author_bytes":p.author_bytes,"emitted_native_bytes":p.emitted_bytes})).collect::<Vec<_>>(),
            "complete_factory_shader_bytes":null,"source_bytes_limit":"完整Factory shader未留存，author/emission字节不等同Factory源码或显存",
            "device":format!("{:?}",context.adapter().get_info()),"device_limits":format!("{:?}",context.device().limits()),
            "performance_scope":"固定8暖帧CPU encode及提交+同步读回墙时；不是GPU帧时/专业场景性能达标"
        }),
    );
}
