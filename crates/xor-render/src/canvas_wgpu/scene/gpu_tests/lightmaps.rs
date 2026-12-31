//! 同一actual GPU合同覆盖静态E/π、双atlas、无输出默认、失效与恢复/COW/取消。
use super::*;
#[path = "lightmaps/fixture.rs"]
mod fixture;
#[path = "lightmaps/lifecycle.rs"]
mod lifecycle;
#[path = "lightmaps/oracle.rs"]
mod oracle;
#[path = "lightmaps/pending.rs"]
mod pending;
#[path = "lightmaps/values.rs"]
mod values;
#[path = "lightmaps/world.rs"]
mod world;
#[path = "lightmaps/world_cpu.rs"]
mod world_cpu;

#[test]
#[ignore = "真实 GPU：首帧写入静态光照后保持未提交，下一编码器须借原凭证重放"]
fn first_lightmap_upload_survives_abandoned_encoder() {
    let context = super::shared_surface::fixture::context_with_sampled_limit(false, 32);
    let (d, q) = (context.device(), context.queue());
    let (scene, assets) = fixture::data();
    let mut r = fixture::renderer_context(&context, &scene, &assets, false);
    let first = fixture::pending(&mut r, d, q);
    let initial = r.scene.graph.lightmap_layout().clone();
    assert_eq!(initial.writes.len(), 1);
    assert_eq!(initial.samples.len(), 1);
    // 首次上传仍挂起，第二帧自身没有新贴图，只能从复制日志获得目标。
    let second = fixture::pending(&mut r, d, q);
    assert_eq!(r.scene.graph.lightmap_layout().as_ref(), initial.as_ref());
    drop(first);
    let replayed = second.submit(d, q);
    let expected = fixture::reference(&r, d, q, &scene, &assets, false);
    fixture::equal("ind05-first-replay", &replayed, &expected);
    let stable = fixture::draw(&mut r, d, q);
    assert!(r.scene.graph.lightmap_layout().writes.is_empty());
    assert_eq!(r.scene.graph.lightmap_layout().samples, initial.samples);
    fixture::equal("ind05-after-retirement", &stable, &expected);
}

#[test]
#[ignore = "真实GPU：静态外部HDR Lightmap的逐实例atlas/间接漫反射和原joint寿命"]
fn ind05_static_hdr_lightmap_is_consumed_per_receiver_and_keeps_transaction_lifetimes() {
    for (route, storage, msaa) in [(0, true, false), (1, false, false), (2, true, true)] {
        if msaa {
            let context = super::shared_surface::fixture::context_with_sampled_limit(false, 32);
            let (scene, assets) = fixture::data();
            let mut renderer = fixture::renderer_context(&context, &scene, &assets, true);
            values::run(
                &mut renderer,
                context.device(),
                context.queue(),
                &scene,
                &assets,
                route,
                storage,
                true,
            );
            continue;
        }
        let (device, queue) = device_with_limits(
            false,
            Some(wgpu::Limits {
                max_sampled_textures_per_shader_stage: 32,
                max_storage_buffers_per_shader_stage: if storage { 8 } else { 0 },
                ..Default::default()
            }),
        );
        let (scene, assets) = fixture::data();
        let mut renderer = fixture::renderer(&device, &scene, &assets, msaa);
        values::run(
            &mut renderer,
            &device,
            &queue,
            &scene,
            &assets,
            route,
            storage,
            msaa,
        );
        if route == 0 {
            lifecycle::run(renderer, &device, &queue, scene, assets);
        }
    }
    // 真实已请求31纹理设备仍可画原主图；Lightmap不是理论adapter支持就称Ready。
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_sampled_textures_per_shader_stage: 31,
            ..Default::default()
        }),
    );
    let (scene, assets) = fixture::data();
    let mut weak = fixture::renderer(&device, &scene, &assets, false);
    let actual = fixture::draw(&mut weak, &device, &queue);
    fixture::save("ind05-weak31-fallback", &actual);
    assert_eq!(weak.diagnostics().lightmap.ready, 0);
    assert_eq!(weak.diagnostics().lightmap.unsupported, 2);
    assert!(weak
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_lightmaps()
        .bindings
        .is_empty());
    assert!(weak.scene.graph.lightmap_layout().samples.is_empty());
    let mut without = scene;
    for o in &mut without.objects {
        o.lightmap = None;
    }
    fixture::equal(
        "ind05-weak31-original",
        &actual,
        &fixture::fresh(&device, &queue, &without, &assets, false),
    );
}
