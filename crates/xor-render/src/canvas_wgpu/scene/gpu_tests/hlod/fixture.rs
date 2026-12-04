//! 红proxy/绿fine是独立图像证据，reference借原mask而不模拟GPU cut。
use super::*;
fn mesh(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        key: key.into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
            .into_iter()
            .map(|position| RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                tangent: [1., 0., 0., 1.],
            })
            .collect::<Vec<_>>()
            .into(),
        indices: Arc::from([0, 1, 2, 0, 2, 3]),
        // 两个相邻三角真bin，避免把feature许可或程序名字当Count消费者。
        submeshes: (0..2)
            .map(|triangle| RenderSubmesh {
                primitive: Default::default(),
                index_start: triangle * 3,
                index_count: 3,
                material_slot: 0,
                edge_indices: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                volume_transform: None,
                default_material: None,
            })
            .collect(),
    }
}
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let assets = RenderAssetSnapshot {
        meshes: vec![mesh("quad"), mesh("coarse")],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "quad".into(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "coarse".into(),
                revision: 1,
                geometric_error_local: 0.00001,
            }],
        }],
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.camera = Some(camera(5.));
    for (id, x, z, scale, color) in [
        ("proxy", 0., 0., [1., 1., 1.], [0.8, 0.1, 0.1, 1.]),
        ("fine-left", -0.5, 0., [0.5, 1., 1.], [0.1, 0.8, 0.1, 1.]),
        ("fine-right", 0.5, 0., [-0.5, 1., 1.], [0.1, 0.8, 0.1, 1.]),
        (
            "independent-background",
            0.,
            -1.,
            [2., 2., 1.],
            [0.02, 0.02, 0.2, 1.],
        ),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
        object.mesh_asset = Some("quad".into());
        object.position = [x, 0., z];
        object.scale = scale;
        object.material.use_inline = true;
        object.material.inline_surface.unlit = true;
        object.material.inline_surface.double_sided = true;
        object.material.inline_surface.base_color = color;
        object.cast_shadows = id != "independent-background";
        scene.objects.push(object);
    }
    scene.hlod_groups = vec![CanvasHlodGroup {
        id: "proxy".into(),
        proxy_object: "proxy".into(),
        fine_objects: vec!["fine-left".into(), "fine-right".into()],
        children: vec![],
        switch_distance: 2.,
        source_proof: None,
    }];
    scene.hlod_groups[0].source_proof =
        Some(capture_hlod_source_proof(&scene, &assets, "proxy").unwrap());
    (scene, assets)
}
fn camera(z: f32) -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [0., 0., z],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        rotation_degrees: [0.; 3],
        cull_mask: CanvasLayerMask::from_bits(3),
        projection: CanvasProjection::Orthographic {
            vertical_size: 3.,
            near: 0.1,
            far: 100.,
        },
    }
}
pub(super) fn views() -> Vec<RenderCanvasRequest> {
    [(0, 48, 5.), (48, 49, 1.)]
        .into_iter()
        .enumerate()
        .map(|(slot, (x, width, z))| RenderCanvasRequest {
            id: format!("e92-view-{slot}"),
            rect: PhysicalCanvasRect::new(x, 0, width, 65),
            profile: RenderCanvasProfile::Game,
            clear_color: [0., 0., 0., 1.],
            auxiliary_outputs: Default::default(),
            view_camera: Some(RenderViewCamera {
                camera: camera(z),
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
        })
        .collect()
}
pub(super) fn config(lod: bool, spatial: bool, m2: bool, msaa: bool) -> ProductionRendererConfig {
    ProductionRendererConfig {
        hlod_mode: HlodMode::AuthoredStatic,
        gpu_occlusion_producer: m2,
        gpu_occlusion_culling: m2,
        scene_msaa: if msaa {
            SceneMsaaMode::Msaa4x
        } else {
            SceneMsaaMode::Disabled
        },
        ..f::config(lod, spatial)
    }
}
pub(super) fn reference(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
    proxy: bool,
) -> Capture {
    let mut exact = scene.clone();
    exact.hlod_groups.clear();
    for object in &mut exact.objects {
        object.layers = CanvasLayerMask::from_bits(match object.id.as_str() {
            "proxy" => 1,
            "fine-left" | "fine-right" => 2,
            _ => 3,
        });
    }
    let mut requests = views.to_vec();
    for (slot, view) in requests.iter_mut().enumerate() {
        view.view_camera.as_mut().unwrap().camera.cull_mask =
            CanvasLayerMask::from_bits(if slot == 0 && proxy { 1 } else { 2 });
    }
    let mut renderer = f::renderer(
        context,
        &exact,
        assets,
        ProductionRendererConfig {
            hlod_mode: HlodMode::Disabled,
            ..config
        },
        false,
    );
    f::draw(&mut renderer, context, &requests)
}
