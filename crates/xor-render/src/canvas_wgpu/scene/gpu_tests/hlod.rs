//! 原GPU消费者真实代理替代；每个子合同都调用同一实际Renderer与Queue。
use super::draw_count::fixture as f;
use super::scene_msaa::fixture::Capture;
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasHlodGroup, CanvasLayerMask, CanvasProjection, CanvasSceneCamera, EnvironmentMode,
    },
    production::{
        capture_hlod_source_proof, HlodMode, RenderAssetSnapshot, RenderMeshAsset,
        RenderMeshLodChain, RenderMeshLodLevel, RenderMeshVertex, RenderSubmesh, SceneMsaaMode,
    },
};
use std::{collections::BTreeSet, sync::Arc};
mod fixture;
mod lifecycle;
mod observation;
mod unknown;
mod variants;

#[test]
#[ignore = "真实GPU：三路HLOD/Count/Main/Surface同cut、独立M1/Shadow、保守来源和immutable A/B原费用"]
fn authored_static_hlod_gpu_cut_preserves_precise_views_and_resource_lifetime() {
    let context = super::shared_surface::fixture::context(false);
    let (scene, assets) = fixture::input();
    let views = fixture::views();
    for (name, lod, spatial, m2, msaa) in [
        ("flat", false, false, false, false),
        ("hism", false, true, false, false),
        ("lod", true, false, false, false),
        ("m2", false, true, true, false),
        ("m2-msaa4", false, true, true, true),
    ] {
        let config = fixture::config(lod, spatial, m2, msaa);
        let mut actual = f::renderer(&context, &scene, &assets, config, false);
        let expected = fixture::reference(&context, &scene, &assets, config, &views, true);
        let capture = f::draw(&mut actual, &context, &views);
        f::equal(&format!("e92-{name}-real-cut"), &capture, &expected);
        observation::sets(&actual, &context, &format!("e92-{name}"), true);
        let passes = &actual.diagnostics().passes;
        let position = |kind| passes.iter().position(|p| *p == kind).unwrap();
        assert!(
            position(ProductionPass::HlodCutUpload)
                < position(if lod {
                    ProductionPass::GpuMeshLod
                } else {
                    ProductionPass::GpuVisibility
                })
        );
        super::draw_count::route::verify(&context, &actual, &[ProductionPass::HdrForward]);
        assert_eq!(actual.diagnostics().hlod.proxy_view_cut_count, 1);
        assert!(actual.diagnostics().hlod.frame_catalog_copy_bytes > 0);
        if spatial {
            assert!(actual
                .scene
                .visibility
                .as_ref()
                .unwrap()
                .scene
                .as_ref()
                .unwrap()
                .hierarchy
                .is_some());
        }
        if m2 {
            observation::seed(&actual, &context, !msaa, name);
        }
        if name == "flat" {
            lifecycle::frames(&mut actual, &context, &scene, &assets, config, &views);
            variants::precise_and_source(&context, &scene, &assets, config, &views);
            variants::shadow(&context, &scene, &assets, config, &views);
            unknown::dynamic_source(&context, &scene, &assets, config, &views);
            lifecycle::budget(&context, &scene, &assets, config, &views);
            lifecycle::last_owner(actual, &context);
        }
    }
    let weak = super::shared_surface::fixture::context(true);
    let config = fixture::config(false, false, false, false);
    let mut actual = f::renderer(&weak, &scene, &assets, config, false);
    let reference = fixture::reference(&weak, &scene, &assets, config, &views, false);
    let capture = f::draw(&mut actual, &weak, &views);
    f::equal("e92-weak-device-fine", &capture, &reference);
    assert!(!actual.diagnostics().hlod.gpu_consumer_available);
    assert_eq!(actual.diagnostics().hlod.proxy_view_cut_count, 0);
    assert!(!actual
        .diagnostics()
        .passes
        .contains(&ProductionPass::HlodCutUpload));
}
