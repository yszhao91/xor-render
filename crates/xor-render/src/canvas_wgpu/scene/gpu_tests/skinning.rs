//! 唯一真实Compute动画合同：主图/ID/normal/motion与原资源账本同一版本。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasAnimationPoseUpdate, CanvasGizmoMode, CanvasProjection, CanvasSceneCamera,
    },
    production::{RenderAssetSnapshot, RenderMeshAsset, SceneMsaaMode},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
pub(super) mod fixture;
mod lifecycle;
mod oracle;
use super::temporal_motion::capture;
const EXTENT: [u32; 2] = [64, 32];
#[test]
#[ignore = "真实GPU：八影响Compute、负零节点、同提交previous、NoRender/取消及费用最后退款"]
fn e79_actual_compute_skinning_surface_motion_and_atomic_owners() {
    let context = super::shared_surface::fixture::context(false);
    for route in [0, 1, 2, 3, 4] {
        let (mut scene, assets) = fixture::scene(false);
        if route == 4 {
            for object in &mut scene.objects {
                object.cast_shadows = true;
            }
            let mut sun = crate::canvas_scene::CanvasSceneLight::new(
                "skin-sun",
                crate::canvas_scene::CanvasLightKind::Directional,
            );
            sun.direction = [0., 0., -1.];
            scene.lights = vec![sun];
        }
        let samples = if route == 2 {
            SceneMsaaMode::Msaa4x
        } else {
            SceneMsaaMode::Disabled
        };
        let mut renderer = fixture::renderer(&context, &scene, &assets, samples, route);
        let requests = fixture::requests(&scene);
        let first = capture::submit(
            capture::encode(&mut renderer, &context, &requests).unwrap(),
            &context,
            &format!("e79-r{route}-bind"),
        );
        oracle::motion(&first, 0.0, false);
        fixture::pose(&mut renderer, &assets, 1, [0.125, 0.0], false);
        let moved = capture::submit(
            capture::encode(&mut renderer, &context, &requests).unwrap(),
            &context,
            &format!("e79-r{route}-moved"),
        );
        oracle::motion(&moved, 0.125, true);
        oracle::vertices(&renderer, &context, 0.125, false);
        oracle::reference(
            &context,
            &scene,
            &assets,
            samples,
            &requests,
            [0.125, 0.0],
            false,
            &moved,
            &renderer,
            &format!("e79-r{route}-reference"),
        );
        let pass = renderer
            .diagnostics()
            .cpu_pass_timings
            .iter()
            .find(|p| p.pass == ProductionPass::Skinning)
            .unwrap();
        assert!(pass.work.compute_dispatches > 0);
        if route > 0 {
            assert!(renderer.diagnostics().work.indirect_indexed_draw_calls > 0);
        }
        if route == 3 {
            assert!(renderer.scene.lod_active_views[0]);
            assert!(
                renderer
                    .diagnostics()
                    .mesh_lod_buffer_memory
                    .selected_capacity_bytes
                    > 0
            );
        }
        if route == 4 {
            assert!(
                renderer
                    .diagnostics()
                    .cpu_pass_timings
                    .iter()
                    .find(|p| p.pass == ProductionPass::ShadowMap)
                    .unwrap()
                    .work
                    .indexed_draw_calls
                    > 0
                    || renderer
                        .diagnostics()
                        .cpu_pass_timings
                        .iter()
                        .find(|p| p.pass == ProductionPass::ShadowMap)
                        .unwrap()
                        .work
                        .indirect_indexed_draw_calls
                        > 0
            );
        }
        if route == 2 {
            assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
            assert!(
                renderer
                    .diagnostics()
                    .work
                    .multi_draw_indexed_indirect_count_calls
                    > 0
            );
        }
    }
    let (scene, assets) = fixture::scene(true);
    let mut renderer = fixture::renderer(&context, &scene, &assets, SceneMsaaMode::Disabled, 0);
    let requests = fixture::requests(&scene);
    let _first = capture::submit(
        capture::encode(&mut renderer, &context, &requests).unwrap(),
        &context,
        "e79-rigid-bind",
    );
    fixture::pose(&mut renderer, &assets, 1, [0.125, 0.0], true);
    let mirrored = capture::submit(
        capture::encode(&mut renderer, &context, &requests).unwrap(),
        &context,
        "e79-rigid-negative",
    );
    oracle::vertices(&renderer, &context, 0.125, true);
    oracle::reference(
        &context,
        &scene,
        &assets,
        SceneMsaaMode::Disabled,
        &requests,
        [0.125, 0.0],
        true,
        &mirrored,
        &renderer,
        "e79-rigid-negative-reference",
    );
    fixture::zero_node(&mut renderer, &assets);
    let _collapsed = capture::submit(
        capture::encode(&mut renderer, &context, &requests).unwrap(),
        &context,
        "e79-rigid-zero-node",
    );
    let observer = renderer.scene.test_skin_snapshot().unwrap();
    for page in 0..observer.pages() {
        let vertex = observer.vertices(page).0;
        let words = super::visibility::read_buffer(
            context.device(),
            context.queue(),
            vertex,
            0,
            vertex.size(),
        );
        for index in observer.dynamic_vertices(page) {
            let first = index as usize * 18;
            assert_eq!(
                [
                    f32::from_bits(words[first]),
                    f32::from_bits(words[first + 1]),
                    f32::from_bits(words[first + 2])
                ],
                [0.125, 0., 0.]
            );
            for lane in [3, 4, 5, 14, 15, 16, 17] {
                assert!(f32::from_bits(words[first + lane]).is_finite());
            }
        }
    }
    drop(observer);
    lifecycle::check(&context);
}
