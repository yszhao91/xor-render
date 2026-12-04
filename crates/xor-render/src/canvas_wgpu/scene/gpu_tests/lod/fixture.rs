//! 作者提供的共面重三角化：细层8三角、粗层2三角，非零声明误差不冒称Hausdorff实测。
use super::*;

pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_mesh_lod: true,
        gpu_visibility: true,
        mesh_lod_screen_error_pixels: 0.5,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        ..Default::default()
    }
}

fn mesh(key: &str, cells: u32) -> RenderMeshAsset {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for y in 0..=cells {
        for x in 0..=cells {
            let u = x as f32 / cells as f32;
            let v = y as f32 / cells as f32;
            vertices.push(RenderMeshVertex {
                position: [2.0 * u - 1.0, 2.0 * v - 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [u, v],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
        }
    }
    for y in 0..cells {
        for x in 0..cells {
            let a = y * (cells + 1) + x;
            indices.extend([a, a + 1, a + cells + 2, a, a + cells + 2, a + cells + 1]);
        }
    }
    let count = indices.len() as u32;
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision: 1,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: count,
            material_slot: 0,
            default_material: None,
        }],
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn assets() -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        meshes: vec![mesh("fine", 2), mesh("coarse", 1)],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "fine".into(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "coarse".into(),
                revision: 1,
                geometric_error_local: 0.125,
            }],
        }],
        ..Default::default()
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn scene() -> CanvasSceneSnapshot {
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.camera = Some(CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0.0, 0.0, 8.0],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        rotation_degrees: [0.0; 3],
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100.0,
        },
    });
    for (id, position) in [("near", [-0.3, 0.0, 5.0]), ("far", [3.0, 0.0, -12.0])] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
        object.mesh_asset = Some("fine".into());
        object.position = position;
        object.scale = [0.4; 3];
        object.cast_shadows = false;
        // 没有光/环境时固定发光保证真正非零HDR，仍保持可选粗层的lit材质资格。
        object.material.inline_surface.emissive_color = [0.25, 0.5, 1.0];
        object.material.inline_surface.emissive_strength = 1.0;
        object.material.inline_surface.double_sided = true;
        scene.objects.push(object);
    }
    scene
}

pub(super) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn views() -> Vec<RenderCanvasRequest> {
    [
        ("large", PhysicalCanvasRect::new(0, 0, 61, 65)),
        ("small-clipped", PhysicalCanvasRect::new(66, 3, 40, 23)),
    ]
    .into_iter()
    .map(|(id, rect)| RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: id.into(),
        rect,
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    })
    .collect()
}

pub(super) fn manual(scene: &CanvasSceneSnapshot, levels: &[u32]) -> CanvasSceneSnapshot {
    let mut scene = scene.clone();
    assert_eq!(scene.objects.len(), levels.len());
    for (object, &level) in scene.objects.iter_mut().zip(levels) {
        object.mesh_asset = Some(if level == 0 { "fine" } else { "coarse" }.into());
    }
    scene
}
