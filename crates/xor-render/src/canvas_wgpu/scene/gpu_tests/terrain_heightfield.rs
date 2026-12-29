//! 真Actor subdraw→GPU选级/接缝→原LOD Args/Count/Main/Surface；CPU不写选级。
use super::*;
use super::{data_layers::fixture as read, draw_count::fixture as f, temporal_motion::capture};
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasLayerMask, CanvasProjection, CanvasSceneCamera, CanvasTerrainBinding, EnvironmentMode,
    },
    production::{RenderAssetSnapshot, RenderTerrainGridAsset, TerrainGridSettings},
};
use std::sync::Arc;
mod fine_normals;
mod fine_position;
mod fine_position_fixture;
mod fine_position_probe;
mod fixture;
mod lifecycle;
mod observation;
mod variants;
#[test]
#[ignore = "真实GPU：GeoMip三Compute/有界缝收紧、分view同Actor ID、Count/Surface/fine Shadow及取消原额度"]
fn heightfield_terrain_actual_gpu_lod_seams_actor_ids_and_lifetime() {
    let context = super::shared_surface::fixture::context(false);
    let (scene, assets) = fixture::input();
    let views = fixture::views();
    let config = fixture::config(true);
    let mut actual = f::renderer(&context, &scene, &assets, config, false);
    let mut exact = f::renderer(&context, &scene, &assets, fixture::config(false), false);
    let image = capture::submit(
        capture::encode(&mut actual, &context, &views).unwrap(),
        &context,
        "terrain-first-gpu",
    );
    let reference = capture::submit(
        capture::encode(&mut exact, &context, &views).unwrap(),
        &context,
        "terrain-first-fine",
    );
    capture::equal_surface(&image, &reference);
    observation::levels(&actual, &context, "terrain-first", [0, 1, 2, 3]);
    observation::actor(&image, &views);
    assert!(actual
        .diagnostics()
        .passes
        .contains(&ProductionPass::GpuMeshLod));
    super::draw_count::route::verify(
        &context,
        &actual,
        &[ProductionPass::HdrForward, ProductionPass::ScreenSurface],
    );
    assert!(exact.scene.terrain_programs.is_none());
    assert_eq!(actual.scene.mesh.instances.len(), 4);
    assert!(actual
        .scene
        .mesh
        .instance_objects
        .iter()
        .all(|id| id.as_deref() == Some("terrain-actor")));
    variants::precise_and_shadow(&context, &scene, &assets, config, &views);
    // 负控重放的是冷启动视图。交换 object_id 与取消恢复会累积其它表面变体，
    // 不能拿后续帧的常驻管线总数作为首帧必需数。
    lifecycle::early_rejection(&context, &scene, &assets, config, &views, &actual);
    lifecycle::frames(&mut actual, &context, &scene, &assets, &views);
    lifecycle::last_owner(actual, &context);
    let weak = super::shared_surface::fixture::context(true);
    let mut a = f::renderer(&weak, &scene, &assets, config, false);
    let mut b = f::renderer(&weak, &scene, &assets, fixture::config(false), false);
    let a_image = capture::submit(
        capture::encode(&mut a, &weak, &views).unwrap(),
        &weak,
        "terrain-weak-fine",
    );
    let b_image = capture::submit(
        capture::encode(&mut b, &weak, &views).unwrap(),
        &weak,
        "terrain-weak-reference",
    );
    capture::equal_surface(&a_image, &b_image);
    assert!(!a.diagnostics().capabilities.gpu_mesh_lod);
    assert!(a.scene.terrain_programs.is_none());
}

#[test]
#[ignore = "真实 GPU：LOD 工作组空间筛选与原视口的逐像素等价性"]
fn spatial_lod_retains_terrain_pixels_and_submission() {
    let context = super::shared_surface::fixture::context(false);
    let (scene, assets) = fixture::input();
    let views = fixture::views();
    let mut settings = fixture::config(true);
    let mut base = f::renderer(&context, &scene, &assets, settings, false);
    settings.gpu_spatial_visibility = true;
    let mut spatial = f::renderer(&context, &scene, &assets, settings, false);
    for _ in 0..2 {
        let a = capture::submit(
            capture::encode(&mut base, &context, &views).unwrap(),
            &context,
            "lod-linear",
        );
        let b = capture::submit(
            capture::encode(&mut spatial, &context, &views).unwrap(),
            &context,
            "lod-spatial",
        );
        capture::equal_surface(&a, &b);
        let caps = &spatial.diagnostics().capabilities;
        assert!(caps.gpu_mesh_lod && caps.gpu_spatial_visibility);
        assert!(spatial.scene.lod_active_views[0]);
    }
    // 完整视锥落在地面上方。此时投影误差度量故意无效，齐次区间仍足够排除所有地块。
    let mut outside = fixture::views();
    let camera = outside[0].view_camera.as_mut().unwrap();
    camera.camera.projection = CanvasProjection::Orthographic {
        vertical_size: 18.,
        near: 0.1,
        far: 2.,
    };
    let a = capture::submit(
        capture::encode(&mut base, &context, &outside).unwrap(),
        &context,
        "far-linear",
    );
    let b = capture::submit(
        capture::encode(&mut spatial, &context, &outside).unwrap(),
        &context,
        "far-spatial",
    );
    capture::equal_surface(&a, &b);
    let selection = spatial.read_submitted_lod(0).unwrap().unwrap();
    assert!(selection.terrain_outside > 0);
    assert_eq!(
        u64::from(selection.terrain_outside),
        selection.source_references[0]
    );
    assert_eq!(selection.live_commands[0], 0);
}
