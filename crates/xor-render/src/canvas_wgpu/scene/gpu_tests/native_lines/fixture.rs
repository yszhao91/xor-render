//! 原RendererConfig默认值和实际设备，不切弱质测试profile绕过默认资格。
use super::*;
use crate::canvas_scene::CanvasGizmoMode;
use std::sync::Arc;
pub(super) fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let camera = shared_surface::fixture::scene_assets().0.camera;
    let mut near = CanvasSceneObject::new("near-source", CanvasSceneShape::Cube);
    near.mesh_asset = Some("native".into());
    near.material.inline_surface.base_color = [0.7, 0.05, 0.05, 1.0];
    let mut far = near.clone();
    far.id = "far-source".into();
    far.position[2] = -1.0;
    far.scale = [-1.0, 1.0, 1.0];
    far.material.inline_surface.base_color = [0.05, 0.7, 0.05, 1.0];
    (
        CanvasSceneSnapshot {
            objects: vec![near, far],
            camera,
            ..Default::default()
        },
        RenderAssetSnapshot {
            meshes: vec![crate::canvas_wgpu::scene::mesh::test_native_line_asset()],
            ..Default::default()
        },
    )
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    samples: SceneMsaaMode,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_msaa: samples,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
pub(super) fn requests(scene: &CanvasSceneSnapshot) -> Vec<RenderCanvasRequest> {
    let mut requests = shared_surface::fixture::requests(CanvasAuxiliaryOutputs {
        depth: true,
        object_id: true,
        ..Default::default()
    });
    for request in &mut requests {
        if request.profile == crate::canvas::RenderCanvasProfile::Cad {
            request.clear_color = [0.78, 0.82, 0.87, 1.0];
        }
        request.view_camera = Some(RenderViewCamera {
            camera: scene.camera.unwrap(),
            cut_revision: 1,
            visibility_distance: Default::default(),
        });
    }
    requests
}
pub(super) fn add_occluder(scene: &mut CanvasSceneSnapshot, assets: &mut RenderAssetSnapshot) {
    let mut surface = shared_surface::fixture::scene_assets().1.meshes.remove(0);
    surface.key = "occluder".into();
    assets.meshes.push(surface);
    let mut object = CanvasSceneObject::new("front-surface", CanvasSceneShape::Plane);
    object.mesh_asset = Some("occluder".into());
    object.position = [0.5, 0.0, 1.0];
    object.scale = [0.5, 1.0, 1.0];
    object.material.inline_surface.unlit = true;
    object.material.inline_surface.base_color = [0.05, 0.05, 0.7, 1.0];
    scene.objects.push(object);
}
