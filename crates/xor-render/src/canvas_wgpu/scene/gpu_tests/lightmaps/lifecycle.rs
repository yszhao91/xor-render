//! 旧命令/NoRender/全取消均保原同版参数和paid owner；恢复不绕过AuthoritativeRebuild。
use super::*;
use crate::production::RenderAssetSnapshot;
pub(super) fn run(
    mut r: WgpuCanvasRenderer,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    mut scene: CanvasSceneSnapshot,
    mut assets: RenderAssetSnapshot,
) {
    let first = fixture::draw(&mut r, d, q);
    target_budget::support::wait(d);
    let budget = r.scene.resident_texture_budget.clone();
    let baseline = budget.used_bytes();
    // A已编码而未提交，B换真正源再先提交；A的旧BG/源/atlas仍必须独立可画。
    let old = fixture::pending(&mut r, d, q);
    let old_owner = r
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_lightmaps()
        .bindings["external-bake"]
        .2
        .clone();
    fixture::install(
        &mut scene,
        &mut assets,
        2,
        [[4., 16., 8., 1.], [16., 2., 4., 1.]],
    );
    r.set_assets(&assets);
    r.set_scene(&scene);
    let changed = fixture::draw(&mut r, d, q);
    fixture::equal(
        "ind05-cow-new",
        &changed,
        &fixture::fresh(d, q, &scene, &assets, false),
    );
    assert_ne!(changed.hdr, first.hdr);
    assert!(budget.used_bytes() >= baseline + 32);
    let new = r
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_lightmaps()
        .bindings["external-bake"]
        .2
        .clone();
    assert!(!old_owner.lease.same_allocation(&new.lease));
    assert_eq!(
        target_budget::support::read(&old_owner.texture, 8, d, q),
        old_owner.source.rgba16f_le()
    );
    let old_capture = old.submit(d, q);
    fixture::equal("ind05-held-old", &old_capture, &first);
    drop(old_owner);
    drop(new);
    // 下一版没有有效view时不Copy/不发布证明，不把CPU来源换版当GPUReady。
    let before = r
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_lightmaps()
        .bindings["external-bake"]
        .2
        .clone();
    let graph = r.scene.graph.lightmap_layout().clone();
    let proof = r
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_lightmaps()
        .published_source;
    fixture::install(
        &mut scene,
        &mut assets,
        3,
        [[16., 8., 4., 1.], [4., 2., 16., 1.]],
    );
    r.set_assets(&assets);
    r.set_scene(&scene);
    let no = target_budget::support::encode_requests(&mut r, d, q, [64; 2], [64; 2], &[]).unwrap();
    q.submit([no.encoder.finish()]);
    target_budget::support::wait(d);
    let cache = &r.scene.materials.as_ref().unwrap().test_lightmaps();
    assert!(cache.bindings["external-bake"]
        .2
        .lease
        .same_allocation(&before.lease));
    assert_eq!(cache.published_source, proof);
    assert_eq!(r.scene.graph.lightmap_layout().as_ref(), graph.as_ref());
    let after = fixture::draw(&mut r, d, q);
    fixture::equal(
        "ind05-norender-resume",
        &after,
        &fixture::fresh(d, q, &scene, &assets, false),
    );
    drop(before);
    assert_eq!(r.diagnostics().lightmap.ready, 2);
    // 唯一未提交更新真正取消；后续原恢复重新Copy并按实际双atlas重建。
    fixture::install(
        &mut scene,
        &mut assets,
        4,
        [[2., 16., 4., 1.], [8., 4., 16., 1.]],
    );
    r.set_assets(&assets);
    r.set_scene(&scene);
    let cancelled = fixture::pending(&mut r, d, q);
    drop(cancelled);
    let recovered = fixture::draw(&mut r, d, q);
    fixture::equal(
        "ind05-cancel-recovery",
        &recovered,
        &fixture::fresh(d, q, &scene, &assets, false),
    );
    assert!(r.diagnostics().scene_mesh_rebuilt);
    assert_eq!(r.diagnostics().lightmap.ready, 2);
    assert_ne!(
        fixture::parameters(&r, 0).signature(),
        fixture::parameters(&r, 1).signature()
    );
    // 静态TRS实际改变使旧source receipt失效；主图精确回原环境，而不是旧GI。
    scene.objects[0].position[0] += 0.125;
    r.set_scene(&scene);
    let stale = fixture::draw(&mut r, d, q);
    assert_eq!(r.diagnostics().lightmap.ready, 0);
    assert_eq!(r.diagnostics().lightmap.stale, 2);
    let mut plain = scene.clone();
    for o in &mut plain.objects {
        o.lightmap = None;
    }
    fixture::equal(
        "ind05-stale-fallback",
        &stale,
        &fixture::fresh(d, q, &plain, &assets, false),
    );
    // 真正旧编码拥有GPU费用；Renderer析构不能预退，最后提交完成才能退款。
    fixture::install(
        &mut scene,
        &mut assets,
        5,
        [[8., 4., 2., 1.], [2., 8., 4., 1.]],
    );
    r.set_assets(&assets);
    r.set_scene(&scene);
    let _ = fixture::draw(&mut r, d, q);
    let held = fixture::pending(&mut r, d, q);
    drop(r);
    assert!(budget.used_bytes() >= 32);
    let got = held.submit(d, q);
    fixture::save("ind05-renderer-drop-old-command", &got);
    target_budget::support::wait(d);
    assert_eq!(budget.used_bytes(), 0, "最后实际owner费用全额退回");
    super::world::run(d, q);
}
