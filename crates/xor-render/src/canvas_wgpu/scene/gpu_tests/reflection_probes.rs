//! 原正常帧真实源派生/Main消费/取消/COW与最后退款的一项合并合同。
use super::*;
#[path = "reflection_probes/directions.rs"]
mod directions;
#[path = "reflection_probes/fixture.rs"]
mod fixture;
#[path = "reflection_probes/lifecycle.rs"]
mod lifecycle;
#[path = "reflection_probes/reference.rs"]
mod reference;
use super::sheen_environment::capture as readback;
#[test]
#[ignore = "真实GPU：两个assigned HDR探针与global共享Cook/DFG，实际Main及旧命令票据"]
fn e93_assigned_hdr_probes_mix_and_keep_atomic_version_lifetimes() {
    let (device, queue) = device(false);
    directions::verify(&device, &queue);
    let (mut renderer, mut scene, mut assets) = fixture::scene(&device, true);
    let budget = renderer.scene.environment.test_budget();
    let a = fixture::ready(&mut renderer, &device, &queue, "e93-initial");
    let snapshot = renderer
        .scene
        .environment
        .reflection_probe_binding_snapshot()
        .unwrap();
    let (mut reference, _, _) = fixture::scene(&device, false);
    let expected = fixture::ready(&mut reference, &device, &queue, "e93-independent-global");
    let (mut sky_reference, mut sky_scene, _) = fixture::scene(&device, true);
    sky_scene.reflection_probes.clear();
    sky_reference.set_scene(&sky_scene);
    let sky = fixture::ready(
        &mut sky_reference,
        &device,
        &queue,
        "e93-global-sky-preserved",
    );
    reference::compare(&a, &expected, &sky);
    drop(sky_reference);
    drop(reference);
    let raw = readback::cube(&snapshot.cubes[0].texture, &device, &queue);
    image::save("e93-probe-red-cube", "rgba16f", &raw);
    for pixel in raw.as_chunks::<8>().0 {
        let n = hdr_probe::pixel(pixel, 0);
        assert!((n[0] - 1.).abs() < 0.003 && n[1].abs() < 0.00001 && n[2].abs() < 0.00001);
    }
    lifecycle::run(
        &mut renderer,
        &mut scene,
        &mut assets,
        &device,
        &queue,
        &snapshot,
        &a,
    );
    // Renderer已drop后，实际旧encoder仍持同Cube/params/DFG票据。
    let mut held = device.create_command_encoder(&Default::default());
    let mapped = readback::encode_cube(&snapshot.cubes[0].texture, &mut held, &device);
    {
        let mut uploads = renderer.upload_pool.begin(&device).unwrap();
        snapshot.retain_resources(&mut uploads);
        uploads.finish(&mut held);
    }
    drop(snapshot);
    drop(renderer);
    assert!(budget.used_bytes() > 0);
    queue.submit([held.finish()]);
    let actual = readback::mapped(mapped, &device);
    image::save("e93-renderer-dropped-old-cube", "rgba16f", &actual);
    assert_eq!(actual, raw);
    assert_eq!(budget.used_bytes(), 0, "最后真实reader退出才退原逻辑账本");
}
