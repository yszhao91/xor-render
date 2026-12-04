//! 已收费真实配对owner：NoRender保留、取消恢复、PSO/一字节联合早拒绝和最后退款。
use super::*;
fn settle(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    super::super::target_budget::support::wait(context.device());
    drop(renderer.upload_pool.begin(context.device()).unwrap());
}
pub(super) fn check(context: &Arc<GpuContext>) {
    let (scene, assets) = fixture::data();
    let config = fixture::config(SceneMsaaMode::Disabled, SpecularAaMode::Disabled);
    let request = fixture::request();
    let mut r = fixture::renderer(context, &scene, &assets, config);
    let empty = capture::encode(&mut r, context, &[]).unwrap();
    context.submit_frame(empty).unwrap();
    settle(&mut r, context);
    assert_eq!(r.scene.pipelines.glass_pipeline_count(), 0);
    assert!(r.scene.test_glass_owners().is_none());
    let first = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-lifetime-first",
    );
    settle(&mut r, context);
    let old = r.scene.test_glass_owners().unwrap();
    let table = r.scene.instance_buffers.resource_budget().clone();
    let target = r.scene.target_budget.clone();
    let resident = r.scene.resident_texture_budget.clone();
    let first_target = target.used_bytes();
    let fees = (table.used_bytes(), target.used_bytes());
    let identity_bytes = r.scene.surface_identity.as_ref().unwrap().logical_bytes();
    let glass_bytes = old.leases.iter().map(|l| l.bytes()).sum::<u64>();
    let empty = capture::encode(&mut r, context, &[]).unwrap();
    context.submit_frame(empty).unwrap();
    settle(&mut r, context);
    assert_eq!(
        (table.used_bytes(), target.used_bytes()),
        (fees.0, fees.1 - identity_bytes),
        "NoRender保玻璃owner，原无需求的共享ID目录按实际descriptor精确退款"
    );
    assert!(
        r.scene.surface_identity.is_none(),
        "空辅助需求不保无人读取的ID目录"
    );
    let same = r.scene.test_glass_owners().unwrap();
    assert_eq!(
        same.leases.iter().map(|l| l.bytes()).sum::<u64>(),
        glass_bytes
    );
    assert_eq!(same.uniforms, old.uniforms);
    assert_eq!(same.backgrounds, old.backgrounds);
    drop(same);
    let stable = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-norender-return",
    );
    capture::equal(&first, &stable);
    let mut changed = scene.clone();
    changed.objects[0].position[0] = 0.125;
    changed.objects[0].scale[2] = 0.75;
    changed.objects[0].material.inline_surface.volume = Some(xor_asset::VolumeParameters {
        thickness: 0.5,
        attenuation_distance: xor_asset::VolumeAttenuationDistance::Finite(1.),
        attenuation_color: [0.3, 0.6, 1.],
    });
    r.set_scene(&changed);
    let canceled = capture::encode(&mut r, context, std::slice::from_ref(&request)).unwrap();
    drop(canceled);
    let actual = capture::draw(
        &mut r,
        context,
        std::slice::from_ref(&request),
        "e78-cancel-real-recovery",
    );
    settle(&mut r, context);
    let newer = r.scene.test_glass_owners().unwrap();
    assert_ne!(
        newer.uniforms[1], old.uniforms[1],
        "正厚度/真实TRS改变必须新逆度量owner"
    );
    drop(newer);
    let mut fresh = fixture::renderer(context, &changed, &assets, config);
    let expected = capture::draw(
        &mut fresh,
        context,
        std::slice::from_ref(&request),
        "e78-cancel-fresh-reference",
    );
    capture::equal(&actual, &expected);
    drop(fresh);
    settle(&mut r, context);
    drop(r);
    super::super::target_budget::support::wait(context.device());
    let draw_bytes = old.uniforms[1].size();
    let all = old.leases.iter().map(|l| l.bytes()).sum::<u64>();
    assert_eq!(
        table.used_bytes(),
        draw_bytes,
        "最后观察者只持真实draw aligned slab"
    );
    assert_eq!(
        target.used_bytes(),
        all - draw_bytes,
        "最后观察者真实view和两背景票据"
    );
    assert_eq!(resident.used_bytes(), 0);
    drop(old);
    assert_eq!((table.used_bytes(), target.used_bytes()), (0, 0));
    program_rejection(context, &scene, &assets);
    let mut low = config;
    low.target_budget_bytes = first_target - 1;
    let mut low_r = fixture::renderer(context, &scene, &assets, low);
    let old_fees = (
        low_r.scene.target_budget.used_bytes(),
        low_r.scene.instance_buffers.resource_budget().used_bytes(),
    );
    assert!(
        matches!(
            capture::encode(&mut low_r, context, &[request]),
            Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
        ),
        "实际完整target联合峰值少一字节必须拒绝"
    );
    assert_eq!(
        (
            low_r.scene.target_budget.used_bytes(),
            low_r.scene.instance_buffers.resource_budget().used_bytes()
        ),
        old_fees
    );
    assert!(low_r.scene.test_glass_owners().is_none());
    assert_eq!(low_r.scene.pipelines.glass_pipeline_count(), 0);
}
fn program_rejection(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut config = fixture::config(SceneMsaaMode::Disabled, SpecularAaMode::Disabled);
    config.scene_optional_pipeline_limit = 0;
    let mut r = fixture::renderer(context, scene, assets, config);
    let empty = capture::encode(&mut r, context, &[]).unwrap();
    context.submit_frame(empty).unwrap();
    settle(&mut r, context);
    let fees = (
        r.scene.target_budget.used_bytes(),
        r.scene.instance_buffers.resource_budget().used_bytes(),
    );
    let cache = r.scene.materials.as_ref().unwrap().glass_graph_buffers();
    assert_eq!(cache.len(), 1, "NoRender96B真实采样已准入但不建glass PSO");
    assert!(matches!(
        capture::encode(&mut r, context, &[fixture::request()]),
        Err(CanvasRenderError::SceneProgramBudgetExceeded { .. })
    ));
    assert_eq!(
        (
            r.scene.target_budget.used_bytes(),
            r.scene.instance_buffers.resource_budget().used_bytes()
        ),
        fees
    );
    assert_eq!(
        r.scene.materials.as_ref().unwrap().glass_graph_buffers(),
        cache
    );
    assert!(r.scene.test_glass_owners().is_none());
}
