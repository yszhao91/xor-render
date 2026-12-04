//! 实际多灯Compute/FS读者与可重放参数Copy分别保留；空帧不能续命无关读资源。
use super::super::{local_lighting_support, target_budget::support as frame, *};

fn fixture(count: usize) -> (CanvasSceneSnapshot, crate::production::RenderAssetSnapshot) {
    let (mut scene, assets) = local_lighting_support::fixture(count);
    for (index, light) in scene.lights.iter_mut().enumerate() {
        light.position = [(index % 8) as f32 * 0.05 - 0.2, 0.1, 1.2];
        light.color = [0.4, 0.6, 0.8];
        light.intensity = 1200.0 / count as f32;
    }
    (scene, assets)
}

fn configured(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

#[test]
#[ignore = "真实GPU：空帧重放真实160B参数Copy，旧灯表/mask纯读不被继承，最后owner退款"]
fn no_render_replay_releases_old_light_reads_but_retains_actual_parameter_copy() {
    let (device, queue) = device(false);
    for depth in [false, true] {
        let mut config = local_lighting_support::config();
        config.gpu_local_light_depth = depth;
        let (a, assets) = fixture(33);
        let (b, _) = fixture(65);
        let mut renderer = configured(&device, &a, &assets, config);
        frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        drop(renderer.upload_pool.begin(&device).unwrap());
        let old_capacity = if depth { 4544 } else { 4288 };
        assert_eq!(
            renderer.scene.local_lighting.budget.used_bytes(),
            old_capacity
        );

        // 稳定原帧确实执行Compute/FS，但灯表0B上传；日志仅参数160B及场景/Post uniforms。
        let actual_reader = frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        assert_eq!(renderer.scene.local_lighting.stats.uploaded_light_bytes, 0);
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 3);
        renderer.set_scene(&b);
        let empty = frame::encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[])
            .unwrap();
        assert!(empty.hdr.is_none());
        assert_eq!(
            renderer.scene.local_lighting.stats.uploaded_light_bytes,
            65 * 64
        );
        let held_empty = empty.encoder.finish();
        assert_eq!(
            renderer.scene.local_lighting.budget.used_bytes(),
            old_capacity + 8192
        );
        drop(actual_reader);

        // 后继实际提交清理日志前缀；host空帧仍保留其真实复制及旧参数Copy依赖。
        let empty_tail =
            frame::encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[])
                .unwrap();
        queue.submit([empty_tail.encoder.finish()]);
        frame::wait(&device);
        drop(renderer.upload_pool.begin(&device).unwrap());
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
        assert_eq!(
            renderer.scene.local_lighting.budget.used_bytes(),
            8192 + 160,
            "旧table和XY/Z mask纯读必须退款，真正旧params Copy依赖仍收费"
        );
        assert!(renderer.scene.local_lighting.views.is_empty());

        let actual = frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        let mut fresh = configured(&device, &b, &assets, config);
        let expected = frame::encode(&mut fresh, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        frame::compare(
            &format!("recovery-light-empty-depth-{depth}"),
            &actual,
            &expected,
        );
        drop(renderer.upload_pool.begin(&device).unwrap());
        let budget = renderer.scene.local_lighting.budget.clone();
        drop(renderer);
        assert_eq!(
            budget.used_bytes(),
            8192 + 160,
            "空host命令仍拥有真实新table目标与旧params Copy，不能提前退款"
        );
        drop(held_empty);
        assert_eq!(budget.used_bytes(), 0);
    }
}
