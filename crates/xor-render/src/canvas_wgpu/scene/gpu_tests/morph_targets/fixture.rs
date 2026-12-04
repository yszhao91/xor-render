//! 同source矩阵固定；第52目标真正改变P/N/T，另一目标允许负/大权重。
use super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests) fn scene(
    rigid: bool,
    route: u32,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = base::scene(rigid);
    let animation = Arc::make_mut(assets.meshes[0].animation.as_mut().unwrap());
    let source = Arc::make_mut(&mut animation.source);
    source.nodes[0].morph_weights = vec![0.; 52];
    let zero = xor_asset::ModelMorphTarget {
        positions: vec![[0.; 3]; 4],
        normals: vec![],
        tangents: vec![],
    };
    let targets = &mut animation.primitives[0].morph_targets;
    *targets = vec![zero; 52];
    targets[0].positions = vec![[0.25, 0., 0.]; 4];
    targets[51].positions = vec![[0.125, 0., 0.]; 4];
    targets[51].normals = vec![[1., 0., -1.]; 4];
    targets[51].tangents = vec![[-1., 1., 0.]; 4];
    if route == 4 {
        scene.objects[0].cast_shadows = true;
        let mut light = crate::canvas_scene::CanvasSceneLight::new(
            "morph-sun",
            crate::canvas_scene::CanvasLightKind::Directional,
        );
        light.direction = [0., 0., -1.];
        scene.lights = vec![light];
    }
    (scene, assets)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn pose(
    renderer: &mut WgpuCanvasRenderer,
    assets: &RenderAssetSnapshot,
    revision: u64,
    multiple: f32,
) {
    let mesh = &assets.meshes[0];
    let source = &mesh.animation.as_ref().unwrap().source;
    let globals = vec![base::IDENTITY; source.nodes.len()];
    let banks = source
        .skins
        .iter()
        .map(|s| vec![base::IDENTITY; s.joints.len()])
        .collect::<Vec<_>>();
    let mut weights = source
        .nodes
        .iter()
        .map(|n| n.morph_weights.clone())
        .collect::<Vec<_>>();
    weights[0][51] = 1.;
    weights[0][0] = (multiple - 1.) * 0.5;
    renderer
        .apply_animation_pose_updates(&[CanvasAnimationPoseUpdate {
            object_id: "animated",
            mesh_key: &mesh.key,
            mesh_revision: mesh.revision,
            pose_revision: revision,
            source,
            global_transforms: &globals,
            skin_matrices: &banks,
            morph_weights: &weights,
        }])
        .unwrap();
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> capture::Capture {
    capture::submit(
        capture::encode(renderer, context, requests).unwrap(),
        context,
        label,
    )
}
pub(super) fn lifecycle(context: &Arc<GpuContext>) {
    let (scene, assets) = scene(false, 0);
    let requests = base::requests(&scene);
    let mut renderer = base::renderer(context, &scene, &assets, SceneMsaaMode::Disabled, 0);
    let geometry = renderer.scene.geometry_pages.budget().clone();
    let tables = renderer.scene.instance_buffers.resource_budget().clone();
    let first = draw(&mut renderer, context, &requests, "e86-life-first");
    super::verify::motion(&first, 0., false);
    pose(&mut renderer, &assets, 1, 1.);
    let _s = draw(&mut renderer, context, &requests, "e86-life-s");
    pose(&mut renderer, &assets, 2, 2.);
    let a = capture::encode(&mut renderer, context, &requests).unwrap();
    let held_a = renderer.scene.test_skin_snapshot().unwrap();
    pose(&mut renderer, &assets, 3, 3.);
    let b = capture::encode(&mut renderer, context, &requests).unwrap();
    let held_b = renderer.scene.test_skin_snapshot().unwrap();
    assert_ne!(held_a.vertices(0).0, held_b.vertices(0).0);
    let before = renderer.scene.temporal_submitted_sequence();
    drop(a);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), before);
    assert!(!held_a.ready());
    let b = capture::submit(b, context, "e86-cancel-a-submit-b");
    super::verify::motion(&b, 0.25, true);
    super::verify::actual(&renderer, context, 0.375);
    drop((held_a, held_b));
    let observer = renderer.scene.test_skin_snapshot().unwrap();
    let sequence = renderer.scene.temporal_submitted_sequence();
    pose(&mut renderer, &assets, 4, 4.);
    let mut no = requests.clone();
    no[0].rect.width = 0;
    let _no = draw(&mut renderer, context, &no, "e86-no-render");
    let after = renderer.scene.test_skin_snapshot().unwrap();
    assert_eq!(observer.vertices(0).0, after.vertices(0).0);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), sequence);
    drop(after);
    let resumed = draw(&mut renderer, context, &requests, "e86-resume");
    super::verify::motion(&resumed, 0.125, true);
    super::verify::actual(&renderer, context, 0.5);
    let actual = renderer.scene.test_skin_snapshot().unwrap();
    drop(observer);
    // 保住所有额度后真实下一palette/COW准入失败，旧owner/提交序号仍不变。
    let sequence = renderer.scene.temporal_submitted_sequence();
    let spare = tables.limit_bytes() - tables.used_bytes();
    let reservation = tables.reserve(spare).unwrap();
    pose(&mut renderer, &assets, 5, 5.);
    assert!(capture::encode(&mut renderer, context, &requests).is_err());
    assert_eq!(renderer.scene.temporal_submitted_sequence(), sequence);
    drop(reservation);
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(geometry.used_bytes(), actual.geometry_bytes());
    assert_eq!(tables.used_bytes(), actual.table_bytes());
    drop(actual);
    assert_eq!(geometry.used_bytes(), 0);
    assert_eq!(tables.used_bytes(), 0);
}
