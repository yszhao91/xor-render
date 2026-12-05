//! 原ComputeSkin72的真实52目标/独立静态参考/实际提交和最后票据退款。
use super::*;
use super::{skinning::fixture as base, temporal_motion::capture};
use crate::{
    canvas_scene::CanvasAnimationPoseUpdate,
    production::{RenderAssetSnapshot, SceneMsaaMode},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod fixture;
mod verify;
#[test]
#[ignore = "真实GPU：52 morph+八影响/刚体，Main/Surface/Shadow/LOD及同提交previous、取消与末退款"]
fn e86_actual_morph_52_targets_all_geometry_consumers_and_atomic_lifetimes() {
    let context = super::shared_surface::fixture::context(false);
    for (rigid, route) in [(true, 0), (false, 3), (false, 4)] {
        let (scene, assets) = fixture::scene(rigid, route);
        let requests = base::requests(&scene);
        let mut renderer =
            base::renderer(&context, &scene, &assets, SceneMsaaMode::Disabled, route);
        let first = fixture::draw(
            &mut renderer,
            &context,
            &requests,
            &format!("e86-bind-{rigid}-{route}"),
        );
        verify::motion(&first, 0., false);
        let initial = renderer.scene.test_skin_snapshot().unwrap();
        assert_eq!(initial.morph_buffers().len(), 1);
        assert_eq!(initial.morph_buffers()[0].1.bytes(), 16 + 52 * 4 * 48);
        fixture::pose(&mut renderer, &assets, 1, 1.);
        let moved = fixture::draw(
            &mut renderer,
            &context,
            &requests,
            &format!("e86-morph-{rigid}-{route}"),
        );
        verify::actual(&renderer, &context, 0.125);
        verify::motion(&moved, 0.125, true);
        verify::reference(
            &renderer, &context, &scene, &assets, &requests, &moved, 0.125, route,
        );
        let current = renderer.scene.test_skin_snapshot().unwrap();
        assert_eq!(initial.morph_buffers()[0].0, current.morph_buffers()[0].0);
        assert_eq!(
            initial.morph_buffers()[0].1.allocation_identity(),
            current.morph_buffers()[0].1.allocation_identity()
        );
        let graph = renderer.scene.graph.skinning_layout();
        assert!(graph
            .jobs()
            .iter()
            .any(|j| j.morph.is_some_and(|b| b.logical_bytes == 16 + 52 * 4 * 48)));
        drop((initial, current));
    }
    fixture::lifecycle(&context);
}
