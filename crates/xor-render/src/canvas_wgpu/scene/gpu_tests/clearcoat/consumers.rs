//! 主图Direct/Visible/Count/Attributes、Surface基础BG与实际ready IBL共享消费。
use super::super::normal_moments::{capture, oracle};
use super::*;
pub(super) fn storage(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = data::data(payload);
    let request = data::request();
    let mut off = scene.clone();
    off.objects[0]
        .material
        .inline_surface
        .clearcoat
        .as_mut()
        .unwrap()
        .factor = 0.;
    let mut renderer = data::renderer(
        context,
        &off,
        &assets,
        SpecularAaMode::GeometricAndTexture,
        false,
        SceneMsaaMode::Disabled,
    );
    let off_capture = capture::draw(&mut renderer, context, &request, "e75-factor0");
    assert_eq!(renderer.scene.pipelines.coating_pipeline_count(), 0);
    assert!(renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_coating_owners()
        .is_empty());
    let mut absent = off.clone();
    absent.objects[0].material.inline_surface.clearcoat = None;
    absent.objects[0].material.inline_textures.clearcoat = None;
    renderer.set_scene(&absent);
    let absent_capture = capture::draw(&mut renderer, context, &request, "e75-absent-layer");
    capture::equal(&off_capture, &absent_capture);
    renderer.set_scene(&scene);
    let layered = capture::draw(
        &mut renderer,
        context,
        &request,
        "e75-direct-dual-statistics",
    );
    assert_ne!(layered.hdr, off_capture.hdr);
    assert_eq!(
        layered.normal, off_capture.normal,
        "Surface输出仍为base N/r，不把coat混成单lobe"
    );
    let cache = renderer.scene.materials.as_ref().unwrap();
    assert_eq!(cache.test_coating_owners().len(), 1);
    assert_eq!(cache.test_coating_owners()[0].0.size(), 176);
    for key in ["normal-statistics-source", "independent-coat-normal"] {
        assert!(cache.test_normal_moment_planes(Some(key)).is_some());
    }
    let mut visible = data::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::GeometricAndTexture,
        true,
        SceneMsaaMode::Disabled,
    );
    let indirect = capture::draw(
        &mut visible,
        context,
        &request,
        "e75-visible-dual-statistics",
    );
    capture::equal(&indirect, &layered);

    let runs = &visible.scene.mesh.indirect_runs.visible.surface;
    assert_eq!(
        runs.len(),
        1,
        "两真实primitive必须同page同材质合成一个原run"
    );
    assert_eq!(
        runs[0].bins.end - runs[0].bins.start,
        2,
        "Count门禁需要至少两真实bin，单bin合法走普通Indirect"
    );
    assert!(visible.scene.draw_count_active_views[0]);
    assert!(visible.diagnostics().capabilities.gpu_multi_draw_count);
    assert!(
        visible
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls
            > 0,
        "真实Count消费，不能只创建Visible程序"
    );
    let mut mixed = scene.clone();
    mixed.objects[0]
        .material
        .inline_surface
        .clearcoat
        .as_mut()
        .unwrap()
        .factor = 0.;
    let mut second = scene.objects[0].clone();
    second.id = "mixed-positive-coat".into();
    mixed.objects.push(second);
    visible.set_scene(&mixed);
    let mixed_capture = capture::draw(
        &mut visible,
        context,
        &request,
        "e75-mixed-storage-factor0-first",
    );
    assert_eq!(
        visible.scene.mesh.batches.len(),
        2,
        "只有两个原primitive，Storage不得因coat scalar再拆批"
    );
    assert!(
        visible
            .scene
            .mesh
            .batches
            .iter()
            .all(|b| b.instances.end - b.instances.start == 2),
        "每个原primitive批包含factor0和positive两实例"
    );
    assert_eq!(
        visible.scene.mesh.batches[0].material_key, visible.scene.mesh.batches[1].material_key,
        "两个原primitive共享同一个activeOR材质绑定"
    );
    assert_eq!(
        visible
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_coating_owners()
            .len(),
        1
    );
    capture::equal(&mixed_capture, &layered);
    let mut changed = scene.clone();
    changed.objects[0]
        .material
        .inline_surface
        .clearcoat
        .as_mut()
        .unwrap()
        .normal_scale = 0.;
    renderer.set_scene(&changed);
    let zero = capture::draw(&mut renderer, context, &request, "e75-coat-scale0");
    assert_eq!(zero.normal, layered.normal);
    assert_ne!(zero.hdr, layered.hdr);
    record(
        "e75-consumers",
        serde_json::json!({"direct":renderer.diagnostics(),"visible":visible.diagnostics(),"scope":"真实两对m/Q、Surface基础BG、独立UV1变换与signed scale；性能未测"}),
    );
}
pub(super) fn ibl(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (mut scene, mut assets) = data::data(payload);
    scene.lights.clear();
    let environment = xor_asset::importers::environment::EnvironmentPayload::from_rgba32f(
        8,
        4,
        vec![[1., 0.5, 0.25, 1.]; 32].into(),
        Default::default(),
    )
    .unwrap();
    let asset = crate::production::RenderEnvironmentAsset::from_payload(
        "e75-real-hdr",
        "涂层HDR",
        1,
        environment,
    )
    .unwrap();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(asset.asset_key().clone());
    assets.environments.push(asset);
    let request = data::request();
    let mut captures = Vec::new();
    for factor in [0., 0.9] {
        scene.objects[0]
            .material
            .inline_surface
            .clearcoat
            .as_mut()
            .unwrap()
            .factor = factor;
        let mut renderer = data::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::GeometricAndTexture,
            false,
            SceneMsaaMode::Disabled,
        );
        let mut last = None;
        for attempt in 0..8 {
            last = Some(capture::draw(
                &mut renderer,
                context,
                &request,
                &format!("e75-ibl-{factor}-{attempt}"),
            ));
            if renderer.diagnostics().environment.ready {
                break;
            }
        }
        assert!(
            renderer.diagnostics().environment.ready,
            "必须完成真实HDR生成"
        );
        captures.push(last.unwrap());
    }
    assert_eq!(captures[0].normal, captures[1].normal);
    assert_ne!(
        captures[0].hdr, captures[1].hdr,
        "顶层必须进入实际ready IBL，而不只Direct"
    );
}
pub(super) fn attributes(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = data::data(payload);
    let request = data::request();
    let mut renderer = data::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::TextureFootprint,
        false,
        SceneMsaaMode::Msaa4x,
    );
    let active = capture::draw(
        &mut renderer,
        context,
        &request,
        "e75-attrs4x-coat-footprint",
    );
    let mut off = scene.clone();
    off.objects[0]
        .material
        .inline_surface
        .clearcoat
        .as_mut()
        .unwrap()
        .factor = 0.;
    renderer.set_scene(&off);
    let disabled = capture::draw(&mut renderer, context, &request, "e75-attrs4x-coat-off");
    assert_eq!(active.normal, disabled.normal);
    assert_ne!(active.hdr, disabled.hdr);
    assert!(!renderer.scene.pipelines.storage_instances);
    assert!(oracle::pixels(&active.hdr)
        .iter()
        .flatten()
        .all(|v| v.is_finite()));
}
