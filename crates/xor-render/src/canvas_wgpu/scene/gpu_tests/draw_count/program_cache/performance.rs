//! 两个真实renderer、同Context实际cap；冷单列，2warm/分支后8×ABBA共32正式帧。
use super::*;
use evidence::Sample;

pub(super) fn verify(
    context: &Arc<GpuContext>,
    base: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let config = f::config(true, false);
    let mut fresh = support::renderer(context, base, assets, config);
    let mut cached = support::renderer(context, base, assets, config);
    let mut samples = Vec::new();
    let (a, mut ca) = evidence::measure(&mut fresh, context, base, "e60-perf-cold-a", true);
    let (b, mut cb) = evidence::measure(&mut cached, context, base, "e60-perf-cold-b", true);
    ca.branch = "A_fresh".into();
    ca.phase = "cold".into();
    cb.branch = "B_cached".into();
    cb.phase = "cold".into();
    assert_eq!(ca.program_creation_delta, 1);
    assert_eq!(cb.program_creation_delta, 1);
    f::equal("e60-perf-cold", &a, &b);
    evidence::equal_sources(&fresh, &cached, context, "e60-perf-cold");
    samples.extend([ca, cb]);
    for serial in 0..2 {
        let scene = support::cow_scene(base, serial);
        let (a, sa) = step(&mut fresh, context, &scene, true, "warm", serial, false);
        let (b, sb) = step(&mut cached, context, &scene, false, "warm", serial, false);
        pair(&fresh, &cached, context, (&a, &b), (&sa, &sb), false);
        samples.extend([sa, sb]);
    }
    for group in 0..8 {
        // nth两分支输入严格一致；后半BA与前半AB组成ABBA，而非全A后全B。
        for half in 0..2 {
            let serial = 2 + group * 2 + half;
            let scene = support::cow_scene(base, serial);
            let capture_raw = serial == 2 || serial == 17;
            f::json(
                &format!("e60-perf-input-{serial}"),
                serde_json::json!({
                "serial":serial,"objects":scene.objects.len(),
                "added_ids":scene.objects.iter().skip(base.objects.len()).map(|v|&v.id).collect::<Vec<_>>(),
                "actual_author_camera":scene.camera,"view_masks":[3,3,3],
                "same_context":true,"same_config":format!("{config:?}"),
                "source":"E59已冻结data + 单调有限coarse source；非人为cap3"}),
            );
            let (a, sa, b, sb) = if half == 0 {
                let (a, sa) = step(
                    &mut fresh,
                    context,
                    &scene,
                    true,
                    "formal",
                    serial,
                    capture_raw,
                );
                let (b, sb) = step(
                    &mut cached,
                    context,
                    &scene,
                    false,
                    "formal",
                    serial,
                    capture_raw,
                );
                (a, sa, b, sb)
            } else {
                let (b, sb) = step(
                    &mut cached,
                    context,
                    &scene,
                    false,
                    "formal",
                    serial,
                    capture_raw,
                );
                let (a, sa) = step(
                    &mut fresh,
                    context,
                    &scene,
                    true,
                    "formal",
                    serial,
                    capture_raw,
                );
                (a, sa, b, sb)
            };
            pair(&fresh, &cached, context, (&a, &b), (&sa, &sb), capture_raw);
            if half == 0 {
                samples.extend([sa, sb]);
            } else {
                samples.extend([sb, sa]);
            }
        }
    }
    f::json(
        "e60-perf-summary",
        serde_json::json!({
        "schema":"XOR_COUNT_PROGRAM_ABBA_COST_V1","actual_max_count":context.indexed_indirect_count_support().max_count().unwrap().get(),
        "config":format!("{config:?}"),"cold_samples":2,"warm_each_branch":2,"formal_groups":8,"formal_frames":32,
        "formal_order":"ABBA×8","samples":samples,
        "program_creations_A":support::creations(&fresh),"program_creations_B":support::creations(&cached),
        "comparison":"A每次真实COW仅cfgtest清程序current；B保留同renderer程序",
        "raw_scope":"2cold与正式A/B首末4帧完整七Buffer/source；所有32metrics/图像与nth sourceArgs",
        "limits":"不清驱动缓存；暖驱动有限COW夹具；非通用FPS/原生编译次数/全VRAM/大建筑收益"}),
    );
    let formal: Vec<_> = samples.iter().filter(|v| v.phase == "formal").collect();
    assert_eq!(formal.len(), 32);
    for group in formal.as_chunks::<4>().0 {
        assert_eq!(
            group.iter().map(|v| v.branch.as_str()).collect::<Vec<_>>(),
            ["A_fresh", "B_cached", "B_cached", "A_fresh"]
        );
    }
    assert_eq!(samples.iter().filter(|v| v.phase == "warm").count(), 4);
    assert_eq!(
        support::creations(&fresh),
        19,
        "cold1+warm2+formal16真实新bundle"
    );
    assert_eq!(support::creations(&cached), 1, "B只冷首用一次bundle");
    s::settle(&mut fresh, context);
    s::settle(&mut cached, context);
    let a = s::Ledgers::new(&fresh);
    let b = s::Ledgers::new(&cached);
    drop((fresh, cached));
    crate::canvas_wgpu::scene::gpu_tests::target_budget::support::wait(context.device());
    a.save("e60-perf-a-final-zero");
    b.save("e60-perf-b-final-zero");
    a.zero();
    b.zero();
}

fn step(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    fresh: bool,
    phase: &str,
    serial: usize,
    capture_raw: bool,
) -> (f::Capture, Sample) {
    s::settle(renderer, context);
    // 成本窗不保活旧程序、BG或lease；Weak防地址复用但不延长PSO寿命。
    let prior = support::program(renderer).downgrade();
    let previous_ids = owner_ids(renderer);
    let before = support::creations(renderer);
    if fresh {
        renderer
            .scene
            .draw_count_program_cache
            .as_mut()
            .unwrap()
            .reset_current();
    }
    renderer.set_scene(scene);
    let branch = if fresh { "a" } else { "b" };
    let label = format!("e60-perf-{phase}-{serial}-{branch}");
    let (capture, mut sample) = evidence::measure(renderer, context, scene, &label, capture_raw);
    let current = support::program(renderer);
    let same = std::sync::Weak::ptr_eq(&prior, &current.downgrade());
    let current_ids = owner_ids(renderer);
    f::json(
        &format!("{label}-identity"),
        serde_json::json!({
        "same_program_arc":same,"same_three_pso_and_bgl":"见normal/LOD生命周期真实强句柄核对；成本帧不保活旧PSO",
        "same_actual_context":current.same_context(context),"creation_before":before,
        "creation_after":support::creations(renderer),"previous_allocation_ids":previous_ids,
        "current_allocation_ids":current_ids,"resource_replacement":true,
        "observer_lifetime":"成本窗只有Weak及原同producer账本数值id，没有旧PSO/BG/Buffer/lease强观察者"}),
    );
    assert_ne!(previous_ids.0, current_ids.0, "实际source版本必须替换");
    for (old, new) in previous_ids.1.iter().zip(current_ids.1) {
        assert_ne!(*old, new, "同原producer账本七Buffer必须各版独立");
    }
    assert!(current.same_context(context));
    if fresh {
        assert!(!same);
        assert_eq!(sample.program_creation_delta, 1);
        assert_eq!(support::creations(renderer), before + 1);
    } else {
        assert!(same);
        assert_eq!(sample.program_creation_delta, 0);
        assert_eq!(sample.program_creation_cpu_ns, 0);
        assert_eq!(support::creations(renderer), before);
    }
    drop(current);
    sample.branch = if fresh { "A_fresh" } else { "B_cached" }.into();
    sample.phase = phase.into();
    sample.serial = Some(serial);
    f::json(
        &format!("{label}-classified-cost"),
        serde_json::json!({"sample":sample}),
    );
    (capture, sample)
}

fn owner_ids(renderer: &WgpuCanvasRenderer) -> (u64, [u64; 7]) {
    // 数值id只在本测试固定的原producer账本中比较；不借非拥有地址或冒充跨域身份。
    let owner = o::count(renderer).unwrap();
    (
        owner.source_args_lease().id(),
        owner.leases().each_ref().map(|v| v.id()),
    )
}

fn pair(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    captures: (&f::Capture, &f::Capture),
    samples: (&Sample, &Sample),
    full_raw: bool,
) {
    let (a, b) = captures;
    let (sa, sb) = samples;
    let label = format!("e60-perf-pair-{}-{}", sa.phase, sa.serial.unwrap());
    // 两份RGBA/HDR已在measure各自落原件；这里保存配对目录再断言，避免重复图片附件。
    f::json(
        &label,
        serde_json::json!({"actual_label":sa.label,"reference_label":sb.label,
        "serial":sa.serial,"actual_frame":sa.frame_index,"reference_frame":sb.frame_index,
        "strict_rgba":a.output==b.output,"strict_hdr":a.hdr==b.hdr,"raw_full":full_raw}),
    );
    assert_eq!(a.output, b.output, "{label}完整RGBA");
    assert_eq!(a.hdr, b.hdr, "{label}完整HDR");
    assert_eq!(sa.serial, sb.serial);
    if full_raw {
        evidence::equal_sources(actual, reference, context, &label);
    } else {
        evidence::equal_args(actual, reference, context, &label);
    }
}
