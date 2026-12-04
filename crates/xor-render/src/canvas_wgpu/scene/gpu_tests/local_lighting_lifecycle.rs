//! 多灯表的延迟/取消/扩容、来源替换，以及明确拒绝后恢复。
use super::local_lighting_support::{config, encode, fixture};
use super::*;
use crate::canvas_scene::CanvasSceneChangeLog;
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn pixels(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实GPU：多灯表延迟帧/取消扩容/来源替换及删灯复用的实际图像与独立装配一致"]
fn forward_plus_light_versions_survive_cancel_growth_and_source_replacement() {
    let (device, queue) = device(false);
    let config = config();
    let (mut scene, assets) = fixture(6);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    pixels(&mut renderer, &device, &queue);
    scene.lights[4].color = [1.0, 0.05, 0.05];
    renderer.set_scene(&scene);
    let first_scene = scene.clone();
    let (first_texture, first) = encode(&mut renderer, &device, &queue).unwrap();
    scene.lights[4].color = [0.05, 1.0, 0.05];
    let mut appended = scene.lights[0].clone();
    for index in 6..9 {
        appended.id = format!("expanded-{index}");
        appended.position[0] = 0.2 * index as f32 - 1.0;
        scene.lights.push(appended.clone());
    }
    renderer.set_scene(&scene);
    let (_, cancelled) = encode(&mut renderer, &device, &queue).unwrap();
    scene.lights[4].color = [0.05, 0.05, 1.0];
    renderer.set_scene(&scene);
    let (last_texture, last) = encode(&mut renderer, &device, &queue).unwrap();
    drop(cancelled);
    queue.submit([first.finish(), last.finish()]);
    for (phase, texture, snapshot) in [
        ("delayed-first", first_texture, first_scene),
        ("cancelled-growth-later", last_texture, scene.clone()),
    ] {
        let actual = super::image::pixels(&texture, &device, &queue);
        let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        reference.set_assets(&assets);
        reference.set_scene(&snapshot);
        assert_eq!(
            actual,
            pixels(&mut reference, &device, &queue),
            "{phase} 灯表/目录版本串帧"
        );
        super::image::save(&format!("local-lifecycle-{phase}"), "rgba", &actual);
    }
    scene.lights.reverse();
    scene.lights.remove(0);
    let mut reused = scene.lights[0].clone();
    reused.id = "reused-light-slot".into();
    reused.position = [-0.4, 0.1, 1.0];
    reused.color = [0.1, 0.8, 1.0];
    scene.lights.insert(0, reused);
    let mut source = CanvasSceneChangeLog::default();
    source.record_full();
    renderer.sync_scene(&scene, &source).unwrap();
    let actual = pixels(&mut renderer, &device, &queue);
    let mut reference = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    reference.set_assets(&assets);
    reference.set_scene(&scene);
    assert_eq!(actual, pixels(&mut reference, &device, &queue));
    super::image::save("local-lifecycle-new-source-reused", "rgba", &actual);
    pixels(&mut renderer, &device, &queue);
    assert_eq!(
        renderer.diagnostics().local_lighting.uploaded_light_bytes,
        0
    );
}

#[test]
#[ignore = "真实GPU：关闭多灯/无Storage/共同容量不足均明确拒绝，第4灯有效场景可恢复"]
fn unsupported_and_over_budget_local_lights_reject_without_poisoning_prior_scene() {
    for storage in [true, false] {
        let (device, queue) = device_with_limits(
            false,
            (!storage).then_some(wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }),
        );
        for budget in if storage {
            &[false, true][..]
        } else {
            &[false][..]
        } {
            let mut config = config();
            config.gpu_local_lights = *budget;
            if *budget {
                // 含64B初始化种子与256B四灯版本的交叠；五灯新512B版本仍被拒绝。
                config.local_lighting_budget_bytes = 320;
            }
            let (mut scene, assets) = fixture(4);
            let prior_scene = scene.clone();
            let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
            renderer.set_assets(&assets);
            renderer.set_scene(&scene);
            let prior = pixels(&mut renderer, &device, &queue);
            scene.lights = fixture(5).0.lights;
            renderer.set_scene(&scene);
            let error = match encode(&mut renderer, &device, &queue) {
                Err(error) => error,
                Ok(_) => panic!("多灯不能静默截成4灯：storage={storage} budget={budget}"),
            };
            if *budget {
                assert!(matches!(
                    error,
                    CanvasRenderError::GpuResourceBudgetExceeded { .. }
                ));
            } else {
                assert!(matches!(error, CanvasRenderError::InvalidSceneLight { .. }));
            }
            renderer.set_scene(&prior_scene);
            assert_eq!(pixels(&mut renderer, &device, &queue), prior);
            pixels(&mut renderer, &device, &queue);
            assert_eq!(
                renderer.diagnostics().local_lighting.uploaded_light_bytes,
                0
            );
        }
    }
}
