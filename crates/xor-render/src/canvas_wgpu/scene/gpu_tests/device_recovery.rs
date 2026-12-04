//! 孤立真实设备主动Destroy；不是驱动故障/TDR或原生窗口恢复验收。
mod async_publication;
use super::temporal_motion::capture;
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{CanvasGizmoMode, EnvironmentMode},
    canvas_wgpu::{resource_budget::ResourceBudget, CanvasRenderError},
    production::RenderAssetSnapshot,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use xor_gpu::{GpuContext, GpuFrameSubmitError};

fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config()).unwrap();
    renderer.set_scene(scene);
    renderer.set_assets(assets);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer
}
fn ledgers(r: &WgpuCanvasRenderer) -> [ResourceBudget; 8] {
    let s = &r.scene;
    [
        s.geometry_pages.budget().clone(),
        s.resident_texture_budget.clone(),
        s.instance_buffers.resource_budget().clone(),
        s.visibility_budget.clone(),
        s.lod_budget.clone(),
        s.target_budget.clone(),
        s.local_lighting.budget.clone(),
        s.occlusion.test_budget(),
    ]
}

#[test]
#[ignore = "真实GPU受控Device.destroy：拒绝旧提交/不发布历史/旧票据寿命/同作者新设备渲染"]
fn e84_controlled_device_loss_rejects_held_frame_and_rebuilds_authoritative_scene() {
    let old = super::scene_msaa::fixture::context();
    let (mut scene, assets) = super::tangent_probe::fixture([1.0; 3], false, false, 1.0);
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.objects[0].material.inline_surface.unlit = true;
    scene.objects[0].material.inline_surface.base_color = [0.5, 0.25, 0.125, 1.0];
    let requests = [RenderCanvasRequest {
        id: "原作者冷恢复".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 32),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: Some(RenderViewCamera {
            camera: scene.camera.unwrap(),
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
        auxiliary_outputs: CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            object_id: true,
            motion_vectors: true,
        },
    }];
    let wakeups = Arc::new(AtomicUsize::new(0));
    let wake = Arc::clone(&wakeups);
    old.set_device_loss_wakeup(move || {
        wake.fetch_add(1, Ordering::Relaxed);
    });
    let mut original = renderer(&old, &scene, &assets);
    let baseline = capture::submit(
        capture::encode(&mut original, &old, &requests).unwrap(),
        &old,
        "e84-before-destroy",
    );
    let previous = original.scene.temporal_submitted_sequence();
    assert!(previous.is_some_and(|sequence| sequence > 0));
    let budgets = ledgers(&original);
    let pending = capture::encode(&mut original, &old, &requests).unwrap();
    let commands = pending.frame.finish();
    let encoded = budgets.each_ref().map(ResourceBudget::used_bytes);
    old.device().destroy();
    let deadline = web_time::Instant::now() + Duration::from_secs(5);
    while old.device_loss().is_none() && web_time::Instant::now() < deadline {
        let _ = old.device().poll(wgpu::PollType::Poll);
        std::thread::yield_now();
    }
    let loss = old
        .device_loss()
        .expect("主动destroy必须触发真实wgpu callback");
    assert_eq!(loss.reason(), wgpu::DeviceLostReason::Destroyed);
    assert_eq!(wakeups.load(Ordering::Relaxed), 1);
    assert_eq!(
        encoded,
        budgets.each_ref().map(ResourceBudget::used_bytes),
        "loss不伪造退款"
    );
    assert!(matches!(
        WgpuCanvasRenderer::try_with_context(&old, FORMAT, 1, config()),
        Err(CanvasRenderError::GpuDeviceLost(_))
    ));
    // 保留原renderer看previous，原participant绝不能在失效submit中晋升。
    let result = old.submit_frame(commands);
    assert!(matches!(result, Err(GpuFrameSubmitError::DeviceLost(ref info)) if info == &loss));
    assert_eq!(original.scene.temporal_submitted_sequence(), previous);
    let held = super::target_budget::support::target_bindings(&original);
    drop(original);
    assert!(budgets[5].used_bytes() > 0, "真实旧BG仍持原target票据");
    drop(held);
    assert!(
        budgets.iter().all(|budget| budget.used_bytes() == 0),
        "最后owner退出才退款"
    );

    let fresh = super::scene_msaa::fixture::context();
    assert!(!Arc::ptr_eq(&old, &fresh));
    assert!(fresh.ensure_available().is_ok());
    let mut recovered = renderer(&fresh, &scene, &assets);
    assert_eq!(recovered.scene.temporal_submitted_sequence(), None);
    let actual = capture::submit(
        capture::encode(&mut recovered, &fresh, &requests).unwrap(),
        &fresh,
        "e84-new-context-original-author",
    );
    assert_eq!(actual.rgba, baseline.rgba, "新设备原作者完整主图严格相等");
    assert_eq!(
        actual.hdr, baseline.hdr,
        "原HDR严格相等，不用CPU假图证明恢复"
    );
    assert_eq!(&actual.raw[..3], &baseline.raw[..3]);
    for (pixel, id) in actual.raw[2].as_chunks::<4>().0.iter().enumerate() {
        if u32::from_le_bytes(*id) != 0 {
            assert_eq!(
                actual.motion(pixel)[2],
                0.0,
                "新设备第一帧不借旧Context历史"
            );
        }
    }
    super::image::save("e84-controlled-destroy", "json", &serde_json::to_vec_pretty(&serde_json::json!({
        "status":"CONTROLLED_DESTROY_NOT_DRIVER_FAULT", "loss":loss.to_string(),
        "original_submitted_sequence":previous,"new_sequence":recovered.scene.temporal_submitted_sequence(),
        "old_encoded_fees":encoded,"old_final_fees":budgets.each_ref().map(ResourceBudget::used_bytes),
        "new_adapter":format!("{:?}",fresh.adapter().get_info()),
        "driver_fault":"UNMEASURED","native_window_recovery":"UNMEASURED","performance":"UNMEASURED"
    })).unwrap());
}
