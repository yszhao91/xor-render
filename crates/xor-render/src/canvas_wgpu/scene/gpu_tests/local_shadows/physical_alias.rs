//! 真实Full别名的取消重放、两种ShadowMask和主图；不以CPU图验证替代GPU输出。
use super::*;
use crate::{canvas_scene::CanvasLightKind, production::ProductionPass, AccessMode};

#[test]
#[ignore = "真实GPU：Full共享根取消后重放到alias B，主图/双阴影与fresh逐字节一致"]
fn full_physical_alias_copy_replay_and_authoritative_rebuild_match_fresh_shadows() {
    let ctx = super::super::data_layers::fixture::context(false);
    let (mut scene, mut assets) = f::data();
    scene.objects[0].material.inline_textures.base_color = Some("b-visible".into());
    scene.objects[5].material.inline_textures.base_color = Some("b-visible".into());
    let mut sun = scene.lights[0].clone();
    sun.id = "physical-alias-sun".into();
    sun.kind = CanvasLightKind::Directional;
    sun.direction = [0.2, -0.3, -1.];
    sun.local_shadow.enabled = false;
    scene.lights.push(sun);
    install(&mut assets, 1, [150, 70, 20, 255]);
    let mut renderer = make(&ctx, &scene, &assets);
    let old = f::draw(&mut renderer, &ctx);
    f::settle(&mut renderer, &ctx);

    install(&mut assets, 2, [30, 160, 60, 255]);
    renderer.set_assets(&assets);
    let first = f::encode(&mut renderer, &ctx, &[request()]).unwrap();
    let first_graph = renderer.scene.graph.material_layout();
    assert_eq!(first_graph.texture_root_slots.as_ref(), &[0, 0]);
    assert_eq!(first_graph.texture_upload_roots.as_ref(), &[0]);
    assert_eq!(first_graph.texture_allocation_ids.as_ref(), &[None, None]);
    assert!(renderer.upload_pool.test_pending_transfer_count() > 0);
    let second = f::encode(&mut renderer, &ctx, &[request()]).unwrap();
    assert!(renderer.diagnostics().replayed_upload_bytes > 0);
    graph_contract(&renderer);
    let cache = renderer.scene.materials.as_ref().unwrap();
    let a = cache.test_asset_texture_with_resource("a-unused");
    let b = cache.test_asset_texture_with_resource("b-visible");
    assert_eq!(a.0, b.0);
    assert!(a.1.same_allocation(&b.1));
    drop(first); // 先依赖真实Copy，再取消原命令；不能触发全取消恢复伪装重放。
    let actual = second.submit(&ctx);
    let fresh = reference(&ctx, &scene, &assets, "physical-alias-replay", &actual);
    assert_ne!(actual.hdr, old.hdr, "新源必须真实改变主图Fragment");
    let depth = renderer.scene.local_shadows.lighting_snapshot().unwrap();
    let actual_depth =
        observation::depth(depth.test_texture(), &ctx, "physical-alias-replay-depth");
    let fresh_depth = observation::depth(
        fresh
            .scene
            .local_shadows
            .lighting_snapshot()
            .unwrap()
            .test_texture(),
        &ctx,
        "physical-alias-fresh-depth",
    );
    assert_eq!(actual_depth, fresh_depth, "七实际Point/Spot投影层逐值一致");
    f::settle(&mut renderer, &ctx);

    // NoRender编码了新的Full Copy但未提交；下一实际帧必须从权威源重建共享根。
    install(&mut assets, 3, [80, 40, 180, 0]);
    renderer.set_assets(&assets);
    let no_render = f::encode(&mut renderer, &ctx, &[]).unwrap();
    let cancelled = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("b-visible");
    drop(no_render);
    let recovered = f::draw(&mut renderer, &ctx);
    reference(&ctx, &scene, &assets, "physical-alias-rebuild", &recovered);
    let rebuilt = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("b-visible");
    assert_ne!(cancelled.0, rebuilt.0);
    assert!(!cancelled.1.same_allocation(&rebuilt.1));
    assert_eq!(
        renderer
            .scene
            .graph
            .material_layout()
            .texture_upload_roots
            .as_ref(),
        &[0]
    );
    let recovered_depth = observation::depth(
        renderer
            .scene
            .local_shadows
            .lighting_snapshot()
            .unwrap()
            .test_texture(),
        &ctx,
        "physical-alias-rebuild-depth",
    );
    assert!(
        recovered_depth[4].iter().all(|value| *value == 1.0),
        "alias B的实际alpha0必须移除+Z面Mask投影，不能继续采旧opaque根"
    );
    f::settle(&mut renderer, &ctx);
    // 权威恢复后首个正式提交仍需为方向光建立可复用的投影。只在相同
    // 筛选工作之间比较稳态上传量，并独立核对变为缓存时消失的一份参数。
    let mut samples = Vec::new();
    for _ in 0..3 {
        let stable = f::draw(&mut renderer, &ctx);
        assert_eq!(stable.hdr, recovered.hdr);
        assert!(renderer
            .scene
            .graph
            .material_layout()
            .texture_upload_roots
            .is_empty());
        assert!(renderer
            .scene
            .graph
            .texture_streaming_layout()
            .writes()
            .is_empty());
        assert!(!renderer
            .scene
            .graph
            .passes()
            .contains(&ProductionPass::SceneUpload));
        assert_eq!(renderer.diagnostics().replayed_upload_bytes, 0);
        let d = renderer.diagnostics();
        let work = |pass| {
            d.cpu_pass_timings
                .iter()
                .find(|p| p.pass == pass)
                .unwrap()
                .work
        };
        samples.push((
            d.frame_upload_bytes,
            work(ProductionPass::ShadowCasterSelection).visibility_candidates,
            work(ProductionPass::GpuVisibility).compute_dispatches,
            work(ProductionPass::ShadowMap).draw_calls,
        ));
        f::settle(&mut renderer, &ctx);
    }
    eprintln!("恢复后上传字节、阴影候选、主视图派发和方向光绘制 {samples:?}");
    let (first, hot) = (samples[0], samples[1]);
    assert_eq!(hot, samples[2], "两个已复用帧的工作量与上传字节必须相等");
    assert_eq!(first.2, hot.2, "主视图筛选工作应一致");
    assert!(first.1 > hot.1 && first.3 > 0);
    assert_eq!(hot.3, 0, "已提交的静态方向光深度应复用");
    assert_eq!(first.0, hot.0 + 176, "仅可少写一个方向光筛选参数块");
}

fn request() -> RenderCanvasRequest {
    super::super::target_budget::support::request(f::EXTENT)
}
fn make(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: true,
        gpu_spatial_visibility: false,
        gpu_mesh_lod: false,
        gpu_multi_draw: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Low,
        default_directional_light_when_empty: false,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(ctx, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
fn install(assets: &mut RenderAssetSnapshot, revision: u64, color: [u8; 4]) {
    let texture = |key: &str, revision| RenderTextureAsset {
        key: key.into(),
        revision,
        srgb: true,
        cooked_bc7: None,
        mip_provenance: None,
        mips: [2, 1]
            .map(|size| RenderTextureMip {
                width: size,
                height: size,
                rgba8: color.repeat((size * size) as usize).into(),
            })
            .into(),
    };
    assets.textures = vec![
        texture("a-unused", revision),
        texture("b-visible", revision + 50),
    ];
}
fn reference(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    label: &str,
    actual: &super::super::target_budget::support::Capture,
) -> WgpuCanvasRenderer {
    let mut fresh = make(ctx, scene, assets);
    let expected = f::draw(&mut fresh, ctx);
    for (suffix, capture) in [("actual", actual), ("fresh", &expected)] {
        super::super::image::save(&format!("{label}-{suffix}"), "rgba", &capture.output);
        super::super::image::save(&format!("{label}-{suffix}"), "rgba16f", &capture.hdr);
    }
    assert_eq!(actual.output, expected.output);
    assert_eq!(actual.hdr, expected.hdr);
    fresh
}
fn graph_contract(renderer: &WgpuCanvasRenderer) {
    let materials = renderer.scene.graph.material_layout();
    assert_eq!(materials.texture_root_slots.as_ref(), &[0, 0]);
    assert!(
        materials.texture_upload_roots.is_empty(),
        "第二帧只重放，不重复新源上传"
    );
    let id = materials.texture_allocation_ids[0].unwrap();
    assert_eq!(materials.texture_allocation_ids[1], Some(id));
    assert!(renderer
        .scene
        .graph
        .texture_streaming_layout()
        .writes()
        .iter()
        .any(|write| write.allocation_id == id));
    let graph = renderer
        .scene
        .graph
        .test_material_access_graph(renderer.scene.config)
        .unwrap();
    let root = graph
        .resources()
        .filter(|r| r.name.starts_with("material_texture_"))
        .map(|r| r.id)
        .collect::<Vec<_>>();
    assert_eq!(root.len(), 1);
    let upload = graph.passes().find(|p| p.name == "SceneUpload").unwrap();
    assert!(upload.outputs.contains(&(root[0], AccessMode::Write)));
    for pass in [
        ProductionPass::HdrForward,
        ProductionPass::ShadowMap,
        ProductionPass::LocalShadowMap,
    ] {
        assert!(renderer.scene.graph.passes().contains(&pass));
        assert!(graph
            .passes()
            .find(|p| p.name == format!("{pass:?}"))
            .unwrap()
            .inputs
            .contains(&(root[0], AccessMode::Read)));
    }
    let facts = serde_json::json!({"logical_keys":["a-unused","b-visible"],
        "root_slots":materials.texture_root_slots, "actual_allocation_id":id,
        "copy_write_resource_id":root[0].0,"replayed_bytes":renderer.diagnostics().replayed_upload_bytes});
    super::super::image::save(
        "physical-alias-replay-graph",
        "json",
        &serde_json::to_vec_pretty(&facts).unwrap(),
    );
    assert!(graph.topological_sort().is_ok());
}
