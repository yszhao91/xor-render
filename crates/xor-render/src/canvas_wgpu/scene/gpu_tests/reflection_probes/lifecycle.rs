//! 同id新源缺失/取消不能把旧Cube与新placement拼版；NoRender保图票据。
use super::*;
use crate::canvas_wgpu::scene::environment::ReflectionProbeBindingSnapshot;
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::RenderAssetSnapshot;
pub(super) fn run(
    renderer: &mut WgpuCanvasRenderer,
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    old: &ReflectionProbeBindingSnapshot,
    initial: &target_budget::support::Capture,
) {
    let saved = assets.environments[1].clone();
    // 同key/revision不同真实源拒绝：准入前不替换旧完整GPU packet。
    assets.environments[1] = fixture::asset("red", [0.125, 0., 0.], 1);
    renderer.set_assets(assets);
    let failed = target_budget::support::encode(renderer, device, queue, [64; 2]);
    assert!(matches!(
        failed,
        Err(CanvasRenderError::EnvironmentIdentityCollision)
    ));
    let retained = renderer
        .scene
        .environment
        .reflection_probe_binding_snapshot()
        .unwrap();
    assert!(old.same_resources(&retained));
    drop(retained);
    assets.environments.remove(1);
    scene.reflection_probes[0].position = [1., 0., 0.];
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    let missing = fixture::frame(renderer, device, queue);
    target_budget::support::compare("e93-pending-missing-retains-old", &missing, initial);
    let same = renderer
        .scene
        .environment
        .reflection_probe_binding_snapshot()
        .unwrap();
    assert!(old.cubes[0].lease.same_allocation(&same.cubes[0].lease));
    assert!(old
        .environment
        .params
        .lease
        .same_allocation(&same.environment.params.lease));
    assert_eq!(
        renderer
            .scene
            .environment
            .stats()
            .reflection_probes
            .retained_old_source,
        1
    );
    drop(same);
    let next = fixture::asset("red", [0.25, 0., 0.], 2);
    assets.environments.insert(1, next);
    renderer.set_assets(assets);
    let cancelled = target_budget::support::encode(renderer, device, queue, [64; 2]).unwrap();
    drop(cancelled);
    readback::wait(device);
    let after_cancel = renderer
        .scene
        .environment
        .reflection_probe_binding_snapshot()
        .unwrap();
    assert!(old.cubes[0]
        .lease
        .same_allocation(&after_cancel.cubes[0].lease));
    drop(after_cancel);
    let changed = fixture::ready(renderer, device, queue, "e93-new-red");
    assert_ne!(changed.hdr, initial.hdr);
    let new = renderer
        .scene
        .environment
        .reflection_probe_binding_snapshot()
        .unwrap();
    assert!(!old.cubes[0].lease.same_allocation(&new.cubes[0].lease));
    assert!(old.cubes[1].lease.same_allocation(&new.cubes[1].lease));
    assert!(old
        .environment
        .dfg
        .lease
        .same_allocation(&new.environment.dfg.lease));
    let none =
        target_budget::support::encode_requests(renderer, device, queue, [64; 2], [64; 2], &[])
            .unwrap();
    queue.submit([none.encoder.finish()]);
    readback::wait(device);
    let no_render = renderer
        .scene
        .environment
        .reflection_probe_binding_snapshot()
        .unwrap();
    assert!(new.same_resources(&no_render));
    drop(no_render);
    drop(new);
    let warm = fixture::frame(renderer, device, queue);
    target_budget::support::compare("e93-warm-after-no-render", &warm, &changed);
    // 两Probe移除恢复原global；没有伪写或强制保留304B当前绑定。
    scene.reflection_probes.clear();
    renderer.set_scene(scene);
    let global = fixture::frame(renderer, device, queue);
    assert!(renderer
        .scene
        .environment
        .reflection_probe_binding_snapshot()
        .is_none());
    assert_ne!(global.hdr, warm.hdr);
    drop(saved);
}
