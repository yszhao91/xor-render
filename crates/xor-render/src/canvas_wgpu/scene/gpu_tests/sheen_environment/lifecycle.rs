//! 取消不晋升Ready；新source真实Cook后不可沿旧Charlie配对，E保持独立共享。
use super::*;
use crate::canvas_wgpu::scene::environment::SheenEnvironmentBindingSnapshot;
use crate::production::RenderAssetSnapshot;

pub(super) fn cold_and_cancel(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    assets: &RenderAssetSnapshot,
    scene: &CanvasSceneSnapshot,
) {
    let plan = fixture::plan(renderer, device, assets, scene, true);
    let graph = plan.planned_graph().unwrap();
    // 首次只有真实E/slab：不存在HDR source或Cube需求也可完成Direct基础能量表。
    assert!(graph.source.is_none() && graph.cube.is_none());
    let ids = [
        graph.energy.lease.allocation_identity(),
        graph.parameters.allocation_identity(),
    ];
    assert_eq!(plan.new_capacity_bytes(), 128 * 128 * 8 + 4 * 256);
    assert!(graph.recipes.iter().all(|d| d.evaluations <= 4_194_304));
    let first_work = plan.evaluation_count();
    let (encoder, actual) = fixture::encode(renderer, device, plan);
    assert_eq!(actual.evaluation_count, first_work);
    let paid = renderer.scene.environment.test_budget().used_bytes();
    drop(graph);
    drop(encoder);
    capture::wait(device);
    renderer.scene.environment.collect_completed();
    assert!(
        !renderer
            .scene
            .environment
            .sheen_binding_snapshot()
            .unwrap()
            .ready
    );
    let retry = fixture::plan(renderer, device, assets, scene, true);
    assert_eq!(retry.new_capacity_bytes(), 0);
    assert_eq!(retry.evaluation_count(), first_work);
    let graph = retry.planned_graph().unwrap();
    assert_eq!(
        ids,
        [
            graph.energy.lease.allocation_identity(),
            graph.parameters.allocation_identity()
        ]
    );
    assert_eq!(renderer.scene.environment.test_budget().used_bytes(), paid);
    drop(graph);
    drop(retry);
    let evaluations = fixture::finish(renderer, device, queue, assets, scene);
    image::save(
        "e80-charlie-cold-batches",
        "json",
        &serde_json::to_vec(&evaluations).unwrap(),
    );
    assert_eq!(evaluations.iter().sum::<u64>(), 50_331_136);
    assert_eq!(renderer.scene.environment.sheen_memory(), (1_179_632, 0));
    assert_eq!(
        renderer.scene.environment.sheen_prepared_pipeline_count(),
        2
    );
    let ready = fixture::plan(renderer, device, assets, scene, true);
    assert_eq!(ready.new_capacity_bytes(), 0);
    assert!(!ready.cook_required());
    drop(ready);
    let before = renderer.scene.environment.sheen_binding_snapshot().unwrap();
    let memory = renderer.scene.environment.sheen_memory();
    let none = super::super::target_budget::support::encode_requests(
        renderer,
        device,
        queue,
        [64; 2],
        [64; 2],
        &[],
    )
    .unwrap();
    queue.submit([none.encoder.finish()]);
    capture::wait(device);
    renderer.scene.environment.collect_completed();
    let after = renderer.scene.environment.sheen_binding_snapshot().unwrap();
    assert!(
        before.same_resources(&after),
        "空view必须保原Ready配对，不能重建环境"
    );
    assert_eq!(renderer.scene.environment.sheen_memory(), memory);
    assert_eq!(
        renderer.scene.environment.sheen_prepared_pipeline_count(),
        2
    );
}
pub(super) fn replace_source(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    assets: &mut RenderAssetSnapshot,
    scene: &mut CanvasSceneSnapshot,
    old: &SheenEnvironmentBindingSnapshot,
) {
    // 旧host实际编码读取旧Cube/E，暂不提交；两Lease随该编码器保持收费。
    let mut old_encoder = device.create_command_encoder(&Default::default());
    let old_read = capture::encode_cube(&old.cube.texture, &mut old_encoder, device);
    {
        let mut uploads = renderer.upload_pool.begin(device).unwrap();
        old.retain_resources(&mut uploads);
        uploads.finish(&mut old_encoder);
    }
    assets.environments = vec![fixture::asset([0.5, 0.25, 0.125], 2)];
    scene.environment.asset_key = Some(assets.environments[0].asset_key().clone());
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    // 同renderer必须编码序提交；先旧reader，再由正常帧安装新source。
    queue.submit([old_encoder.finish()]);
    capture::wait(device);
    let old_bytes = capture::mapped(old_read, device);
    image::save("e80-charlie-old-command", "rgba16f", &old_bytes);
    oracle::constant_cube(&old_bytes, [0.25, 0.5, 1.0]);
    fixture::ready_source(
        renderer,
        device,
        queue,
        &assets.environments[0],
        "e80-sheen-source-b",
    );
    assert!(
        !renderer
            .scene
            .environment
            .sheen_binding_snapshot()
            .unwrap()
            .ready
    );
    let plan = fixture::plan(renderer, device, assets, scene, true);
    let graph = plan.planned_graph().unwrap();
    assert_eq!(plan.new_capacity_bytes(), 1_048_560 + 48 * 256);
    assert!(!old
        .cube
        .lease
        .same_allocation(&graph.cube.as_ref().expect("真实ReadyHDR派生Cube").lease));
    assert!(old.energy.lease.same_allocation(&graph.energy.lease));
    drop(graph);
    drop(plan);
    let evaluations = fixture::finish(renderer, device, queue, assets, scene);
    image::save(
        "e80-charlie-cow-batches",
        "json",
        &serde_json::to_vec(&evaluations).unwrap(),
    );
    assert_eq!(evaluations.iter().sum::<u64>(), 33_553_920);
    let next = renderer.scene.environment.sheen_binding_snapshot().unwrap();
    assert!(next.ready && next.source_version != old.source_version);
    assert!(!next.same_resources(old));
    assert_eq!(renderer.scene.environment.sheen_memory(), (1_179_632, 0));
}
