//! 专门化与同质量通用路径的真实GPU oracle；不关闭材质/光照来制造加速。
use super::local_lighting_support::{config, fixture};
use super::*;
use crate::production::RenderAlphaMode;

fn capture(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实GPU：无贴图专门化保留混合Alpha/IOR/Unlit参数行、方向/局部光与环境"]
fn untextured_specialization_matches_generic_and_reuses_programs() {
    let (device, queue) = device(false);
    let config = config();
    let (mut scene, assets) = fixture(6);
    for i in 1..4 {
        let mut object = scene.objects[0].clone();
        object.id = format!("specialization-row-{i}");
        object.position[0] += i as f32 * 0.2;
        object.position[2] -= i as f32 * 0.1;
        object.material.inline_surface.ior = Some(1.2 + i as f32 * 0.3);
        object.material.inline_surface.base_color[3] = if i == 1 { 0.2 } else { 0.8 };
        object.material.inline_surface.alpha_mode = if i == 3 {
            RenderAlphaMode::Blend
        } else {
            RenderAlphaMode::Mask
        };
        scene.objects.push(object);
    }
    let mut actual = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    // 同一公开预算内无专门化余量，必须仍可运行完整通用路径。
    let mut generic = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            scene_optional_pipeline_limit: 4,
            ..config
        },
    );
    for renderer in [&mut actual, &mut generic] {
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
    }
    let expected = capture(&mut generic, &device, &queue);
    let first = capture(&mut actual, &device, &queue);
    assert!(
        actual.scene.pipelines.untextured_surface(false).is_some(),
        "未启用专门化：compatible={} keys={:?} diagnostics={:?}",
        actual.scene.pipelines.builtin_source.is_some(),
        actual
            .scene
            .mesh
            .batches
            .iter()
            .map(|b| b.material_key.untextured_builtin())
            .collect::<Vec<_>>(),
        actual.diagnostics().scene_programs
    );
    assert!(generic.scene.pipelines.untextured_surface(false).is_none());
    assert_eq!(first, expected);
    let stable = capture(&mut actual, &device, &queue);
    assert_eq!(first, stable);
    assert_eq!(
        actual.diagnostics().scene_programs.frame_created_pipelines,
        0
    );
    scene.environment.mode = crate::canvas_scene::EnvironmentMode::Disabled;
    scene.lights[0].color = [1.0, 0.2, 0.1];
    for renderer in [&mut actual, &mut generic] {
        renderer.set_scene(&scene);
    }
    assert_eq!(
        capture(&mut actual, &device, &queue),
        capture(&mut generic, &device, &queue)
    );
}

#[test]
#[ignore = "真实GPU：专门化候选Scope错误及最终身份拒绝不发布，随后正常重试"]
fn untextured_specialization_failure_keeps_original_publication() {
    for identity in [false, true] {
        let (device, queue) = device(false);
        let (scene, assets) = fixture(6);
        let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config());
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        renderer.scene.test_fail_program_preparation = !identity;
        renderer.scene.test_fail_program_identity = identity;
        assert!(super::local_lighting_support::encode(&mut renderer, &device, &queue).is_err());
        assert!(renderer.scene.pipelines.untextured_surface(false).is_none());
        assert_eq!(renderer.diagnostics().scene_programs.prepared_pipelines, 0);
        capture(&mut renderer, &device, &queue);
        assert!(renderer.scene.pipelines.untextured_surface(false).is_some());
    }
}
