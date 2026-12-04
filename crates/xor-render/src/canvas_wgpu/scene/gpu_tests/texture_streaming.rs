//! 一个真实GPU综合：自动降升尾/分片完成/同源换版/取消/旧owner最后退款。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasGizmoMode, CanvasProjection, CanvasSceneCamera, EnvironmentMode},
    canvas_wgpu::{resource_budget::ResourceLease, WgpuCanvasAttachments},
    production::{
        MaterialTextureResidencyPolicy, MaterialTextureStreamingSettings, RenderAssetSnapshot,
        SpecularAaMode,
    },
};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuFrameEncoder};
mod capture;
mod fixture;
mod lifecycle;
mod observation;

#[test]
#[ignore = "需要真实设备、工厂帧、完整纹理Copy和GPU完成回调"]
fn production_auto_texture_streaming_publishes_only_completed_tails_and_keeps_old_readers() {
    let context = super::scene_msaa::fixture::context();
    let (scene, mut assets) = fixture::input();
    let mut renderer = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(MaterialTextureResidencyPolicy::Auto),
    );
    let account = renderer.scene.resident_texture_budget.clone();
    let staging = renderer.upload_pool.test_reserved_owner();
    let absent = capture::encode(&mut renderer, &context, &[]).unwrap();
    drop(absent);
    assert_eq!(renderer.scene.texture_streaming_stats().candidate_bytes, 0);

    let far = fixture::request(256.);
    let coarse = capture::converge(&mut renderer, &context, &far, [2, 3], "e83-coarse");
    observation::payload(&renderer, &context, &assets, [2, 3], "e83-coarse");
    capture::reference(
        &context,
        &scene,
        &assets,
        &far,
        MaterialTextureResidencyPolicy::MaxDimension(1),
        &coarse,
        "e83-coarse",
    );
    let (fine, held) = lifecycle::upgrade(&mut renderer, &context, &scene, &assets, &far, &coarse);
    observation::payload(&renderer, &context, &assets, [0, 0], "e83-fine");
    let near = fixture::request(2.4);
    capture::reference(
        &context,
        &scene,
        &assets,
        &near,
        MaterialTextureResidencyPolicy::Full,
        &fine,
        "e83-fine",
    );
    assert_ne!(
        fine.rgba, coarse.rgba,
        "实际不同相机和驻留尾必须产生真实图像"
    );

    lifecycle::replace(&mut renderer, &context, &scene, &mut assets, &near);
    // 旧BG和纹理观察者携带同原票据；不能在当前已换版时提前退款。
    drop(renderer);
    super::target_budget::support::wait(context.device());
    assert!(account.used_bytes() > 0);
    drop(held);
    super::target_budget::support::wait(context.device());
    observation::json(
        "e83-final-refund",
        serde_json::json!({"resident":account.used_bytes(),"staging":staging.load(std::sync::atomic::Ordering::Acquire)}),
    );
    assert_eq!(account.used_bytes(), 0);
    assert_eq!(staging.load(std::sync::atomic::Ordering::Acquire), 0);
}
