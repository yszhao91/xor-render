use super::*;

pub(super) fn graph(roughness: f32, emissive: [f32; 3]) -> Arc<MaterialGraph> {
    Arc::new(MaterialGraph::new(
        vec![
            Node {
                id: 100,
                operation: Op::Constant {
                    value: Value::Scalar(roughness),
                },
            },
            Node {
                id: 200,
                operation: Op::Constant {
                    value: Value::Vec3(emissive),
                },
            },
        ],
        Output {
            roughness: Some(100),
            emissive: Some(200),
            ..Default::default()
        },
    ))
}
pub(super) fn sources(
    r: f32,
    e: [f32; 3],
) -> (
    CanvasSceneSnapshot,
    CanvasSceneSnapshot,
    RenderAssetSnapshot,
) {
    let (mut actual, assets) = base::scene_assets();
    actual.environment.mode = EnvironmentMode::Disabled;
    actual.lights.clear();
    let mut reference = actual.clone();
    let graph = graph(r, e);
    for (a, b) in actual.objects.iter_mut().zip(&mut reference.objects) {
        // 相同旧参数配不同图必须保持真实槽身份；不能依赖old参数签名巧合区分。
        a.material.inline_surface.emissive_color = [0.125; 3];
        a.material.inline_surface.emissive_strength = 8.;
        a.material.inline_graph = Some(MaterialGraphOverride::Graph(graph.clone()));
        b.material.inline_surface.emissive_color = e;
        b.material.inline_surface.emissive_strength = 1.;
        b.material.inline_surface.roughness = r;
        b.material.inline_textures.metallic_roughness = None;
    }
    (actual, reference, assets)
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    route: u32,
    samples: SceneMsaaMode,
    limit: u32,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_optional_pipeline_limit: limit,
        scene_msaa: samples,
        gpu_visibility: route > 0,
        gpu_spatial_visibility: route == 2,
        gpu_mesh_lod: route == 3,
        gpu_multi_draw: route >= 2,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
pub(super) fn requests(scene: &CanvasSceneSnapshot) -> Vec<RenderCanvasRequest> {
    vec![RenderCanvasRequest {
        id: "e90-author-view".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 32),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: OUTPUTS,
        view_camera: scene.camera.map(|camera| RenderViewCamera {
            camera,
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    }]
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) -> capture::Capture {
    capture::submit(
        capture::encode(renderer, context, &requests(scene)).unwrap(),
        context,
        label,
    )
}
pub(super) fn reference(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    label: &str,
) -> capture::Capture {
    let mut renderer = renderer(context, 0, samples, 64, scene, assets);
    draw(&mut renderer, context, scene, label)
}
pub(super) fn digest(renderer: &WgpuCanvasRenderer) -> Option<[u8; 32]> {
    renderer
        .scene
        .pipelines
        .author_programs
        .test_catalog_digest()
}
