//! 高度只有第一patch内部突起；其余flat使真正粗层与fine有独立逐字图像参照。
use super::*;
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut heights = vec![0f32; 33 * 9];
    heights[4 * 33 + 4] = 4.;
    let source = Arc::new(
        xor_asset::HeightfieldPayload::from_heights(33, 9, heights.into(), Default::default())
            .unwrap(),
    );
    let settings = TerrainGridSettings {
        chunk_cells: 8,
        pixel_error: 0.5,
    };
    let (mesh, pair) = RenderTerrainGridAsset::from_heightfield(
        "terrain:terrain-actor".into(),
        1,
        source,
        [16., 2., 8.],
        settings,
        16 << 20,
    )
    .unwrap();
    let mut actor = CanvasSceneObject::new("terrain-actor", CanvasSceneShape::Plane);
    actor.mesh_asset = Some(mesh.key.clone());
    actor.scale = [-1., 1.25, 1.];
    actor.cast_shadows = true;
    actor.material.use_inline = true;
    actor.material.inline_surface.double_sided = true;
    actor.material.inline_surface.emissive_color = [0.25, 0.5, 0.75];
    actor.material.inline_surface.emissive_strength = 1.;
    let binding = CanvasTerrainBinding {
        object_id: actor.id.clone(),
        heightfield: None,
        control_map: None,
        size: pair.size(),
        resolution: [33, 9],
        settings,
    };
    let mut scene = CanvasSceneSnapshot {
        objects: vec![actor],
        terrain_bindings: vec![binding],
        camera: Some(camera()),
        ..Default::default()
    };
    scene.environment.mode = EnvironmentMode::Disabled;
    (
        scene,
        RenderAssetSnapshot {
            meshes: vec![mesh],
            terrain_grids: vec![pair],
            ..Default::default()
        },
    )
}
fn camera() -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [0., 24., 0.],
        target: Some([0.; 3]),
        up: Some([0., 0., -1.]),
        rotation_degrees: [0.; 3],
        cull_mask: CanvasLayerMask::ALL,
        projection: CanvasProjection::Orthographic {
            vertical_size: 18.,
            near: 0.1,
            far: 100.,
        },
    }
}
pub(super) fn views() -> Vec<RenderCanvasRequest> {
    (0..2)
        .map(|i| RenderCanvasRequest {
            id: format!("terrain-view-{i}"),
            rect: PhysicalCanvasRect::new(i * 32, 0, 32, 32),
            profile: RenderCanvasProfile::Game,
            clear_color: [0., 0., 0., 1.],
            auxiliary_outputs: CanvasAuxiliaryOutputs {
                depth: true,
                normal_roughness: true,
                object_id: i == 1,
                motion_vectors: false,
            },
            view_camera: Some(RenderViewCamera {
                camera: camera(),
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
        })
        .collect()
}
pub(super) fn config(lod: bool) -> ProductionRendererConfig {
    ProductionRendererConfig {
        geometry_page_bytes: 8 << 20,
        ..f::config(lod, false)
    }
}
