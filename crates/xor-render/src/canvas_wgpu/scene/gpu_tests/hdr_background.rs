//! 背景实际生产帧/原Cube/独立f64相机方向及不可变owner的单一综合合同。
use super::*;
use crate::canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera, EnvironmentMode};
use crate::production::{RenderAssetSnapshot, RenderEnvironmentAsset};
use std::sync::Arc;
use xor_gpu::GpuContext;

mod atmosphere;
mod cloud_shadows;
mod cloud_volume;
mod fixture;
mod lifetime;
mod moon;
mod precipitation;
mod preview;
mod reference;
mod shelter;
mod source;

#[test]
#[ignore = "真实GPU：原HDR背景逐view方向/旋转/强度、模式和旧命令寿命"]
fn original_hdr_cube_background_follows_each_view_and_owned_versions() {
    let context = super::data_layers::fixture::context(true);
    let assets = fixture::assets(1);
    let mut scene = fixture::scene(&assets);
    let mut renderer = fixture::renderer(&context, &scene, &assets);
    let requests = fixture::views();
    let cold = fixture::draw(&mut renderer, &context, &requests, "e63-sky-cold");
    let owner = renderer
        .scene
        .environment
        .test_outputs()
        .unwrap()
        .source_cube
        .unwrap();
    source::save(&context, &owner, &assets);
    reference::verify(&context, &owner, &cold, &requests, 0.0, 1.0, "e63-sky-cold");
    let stable = fixture::draw(&mut renderer, &context, &requests, "e63-sky-stable");
    assert_eq!(cold.output, stable.output);
    assert_eq!(cold.hdr, stable.hdr);
    let memory = renderer.diagnostics().environment.memory;
    assert_eq!(memory.current_scratch_capacity_bytes, 0);
    assert!(memory.current_capacity_bytes >= owner.lease.bytes());
    assert_eq!(renderer.diagnostics().environment.source_updates, 0);
    assert_eq!(renderer.diagnostics().environment.scalar_updates, 0);

    scene.environment.rotation_xyzw = [
        0.0,
        std::f32::consts::FRAC_1_SQRT_2,
        0.0,
        std::f32::consts::FRAC_1_SQRT_2,
    ];
    scene.environment.intensity = 2.0;
    renderer.set_scene(&scene);
    let rotated = fixture::draw(
        &mut renderer,
        &context,
        &requests,
        "e63-sky-rotated-strength2",
    );
    reference::verify(
        &context,
        &owner,
        &rotated,
        &requests,
        90.0,
        2.0,
        "e63-sky-rotated-strength2",
    );
    assert_ne!(cold.hdr, rotated.hdr);
    let updated = renderer
        .scene
        .environment
        .test_outputs()
        .unwrap()
        .source_cube
        .unwrap();
    assert!(owner.lease.same_allocation(&updated.lease));
    assert_eq!(renderer.diagnostics().environment.source_updates, 0);

    scene.environment.intensity = 0.0;
    renderer.set_scene(&scene);
    let dark = fixture::draw(&mut renderer, &context, &requests, "e63-sky-strength0");
    reference::zero(&dark, &requests);
    scene.environment.mode = EnvironmentMode::Disabled;
    renderer.set_scene(&scene);
    let disabled = fixture::draw(&mut renderer, &context, &requests, "e63-sky-disabled");
    reference::clear(&disabled, &requests);
    scene.environment.mode = EnvironmentMode::Preview;
    renderer.set_scene(&scene);
    let preview = fixture::draw(&mut renderer, &context, &requests, "e63-sky-preview");
    assert_ne!(preview.hdr, disabled.hdr);
    preview::verify(&mut renderer, &context, &requests, &mut scene);

    drop(updated);
    drop(owner);
    lifetime::verify(renderer, context, scene, assets, requests);
}
