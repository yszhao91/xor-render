//! 一个真实GPU综合：解析风同Main/Mask/Surface、原路由、Skin/Morph与submitted所有权。
use super::*;
use super::{skinning::fixture as skin, temporal_motion::capture};
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{CanvasGizmoMode, CanvasWindParameters},
    production::{RenderAssetSnapshot, SceneMsaaMode},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod dynamic;
mod fixture;
mod lifecycle;
mod oracle;
mod replay;
const EXTENT: [u32; 2] = [64, 32];
#[test]
#[ignore = "真实GPU：固定解析风、Mask真实LOD、完整位置/帧/TBN与last submitted取消/退款"]
fn e96_actual_wind_all_surface_routes_dynamic_inputs_and_submitted_owners() {
    let context = super::shared_surface::fixture::context(false);
    let attributes = super::shared_surface::fixture::context(true);
    for (route, samples, context, attrs) in [
        (0, SceneMsaaMode::Disabled, &context, false),
        (1, SceneMsaaMode::Disabled, &context, false),
        (2, SceneMsaaMode::Msaa4x, &context, false),
        (3, SceneMsaaMode::Disabled, &context, false),
        (0, SceneMsaaMode::Disabled, &attributes, true),
    ] {
        let (scene, assets) = fixture::scene();
        let requests = fixture::requests(&scene, !attrs);
        let mut r = fixture::renderer(context, &scene, &assets, samples, route);
        assert_eq!(r.scene.pipelines.storage_instances, !attrs);
        let prefix = format!("e96-r{route}-s{}-attrs{attrs}", samples.sample_count());
        let first = fixture::draw(&mut r, context, &requests, &format!("{prefix}-first"));
        if !attrs {
            oracle::motion(&first, 0., false);
        }
        r.set_simulation_time_seconds(0.25).unwrap();
        let moved = fixture::draw(&mut r, context, &requests, &format!("{prefix}-quarter"));
        if !attrs {
            oracle::motion(&moved, 0.25, true);
        }
        fixture::reference(
            context,
            &scene,
            &assets,
            samples,
            &requests,
            0.25,
            &moved,
            &format!("{prefix}-reference"),
        );
        let paused = fixture::draw(&mut r, context, &requests, &format!("{prefix}-paused"));
        if !attrs {
            oracle::motion(&paused, 0., true);
        }
        assert_eq!(moved.rgba, paused.rgba);
        assert_eq!(moved.raw[..3], paused.raw[..3]);
        oracle::routes(&r, context, route, &prefix);
    }
    oracle::jacobian(&context);
    dynamic::check(&context);
    lifecycle::check(&context);
}
