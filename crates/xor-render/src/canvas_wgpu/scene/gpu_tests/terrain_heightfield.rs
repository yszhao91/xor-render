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
    lifecycle::frames(&mut actual, &context, &scene, &assets, &views);
    lifecycle::early_rejection(&context, &scene, &assets, config, &views, &actual);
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
