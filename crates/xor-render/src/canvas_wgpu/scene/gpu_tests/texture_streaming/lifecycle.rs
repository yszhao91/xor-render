//! 已编码A先提交再B；取消片仅在原journal最后退役后重录，不把取消当完成。
use super::*;
pub(super) struct Held {
    _textures: Vec<(wgpu::Texture, ResourceLease)>,
    _groups: Vec<(wgpu::BindGroup, Vec<ResourceLease>)>,
}
pub(super) fn upgrade(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    far: &RenderCanvasRequest,
    coarse: &capture::Capture,
) -> (capture::Capture, Held) {
    let cache = renderer.scene.materials.as_ref().unwrap();
    let mut textures = ["revision-image", "stream-emissive"]
        .map(|key| cache.test_asset_texture_with_resource(key))
        .to_vec();
    textures.extend(
        cache
            .test_normal_moment_planes(Some("revision-image"))
            .unwrap(),
    );
    let held = Held {
        _textures: textures,
        _groups: cache.test_bindings_with_resources(),
    };
    let old = capture::encode(renderer, context, std::slice::from_ref(far)).unwrap();
    let near = fixture::request(2.4);
    let next = capture::encode(renderer, context, std::slice::from_ref(&near)).unwrap();
    assert_eq!(
        observation::firsts(renderer),
        [2, 3],
        "分片未完成不得提前换owner/目录"
    );
    assert!(
        renderer
            .scene
            .texture_streaming_stats()
            .new_padded_copy_bytes
            > 0
    );
    // B录满本帧候选额度，C只真实重放B；丢弃B后提交C仍完成同一Copy票据。
    let expected_copy = renderer.scene.graph.texture_streaming_layout().clone();
    let replay_only = capture::encode(renderer, context, std::slice::from_ref(&near)).unwrap();
    let replay_stats = renderer.scene.texture_streaming_stats();
    assert_eq!(replay_stats.new_padded_copy_bytes, 0);
    assert!(replay_stats.replayed_copy_bytes > 0);
    assert_eq!(
        renderer.scene.graph.texture_streaming_layout(),
        &expected_copy
    );
    assert!(!expected_copy.writes().is_empty());
    assert_eq!(
        renderer
            .scene
            .graph
            .passes()
            .iter()
            .filter(|p| **p == crate::production::ProductionPass::SceneUpload)
            .count(),
        1
    );
    assert_eq!(
        renderer.scene.texture_streaming_graph_owners.len(),
        expected_copy.writes().len()
    );
    drop(next);
    capture::equal(
        "e83-held-old-command",
        &capture::submit(old, context),
        coarse,
    );
    let _ = capture::submit(replay_only, context);
    let canceled = capture::encode(renderer, context, std::slice::from_ref(&near)).unwrap();
    assert!(
        renderer
            .scene
            .texture_streaming_stats()
            .new_padded_copy_bytes
            > 0
    );
    drop(canceled);
    let old_graph = renderer.scene.graph.texture_streaming_layout().clone();
    let no_render = capture::encode(renderer, context, &[]).unwrap();
    assert_eq!(
        renderer
            .scene
            .texture_streaming_stats()
            .new_padded_copy_bytes,
        0
    );
    assert!(Arc::ptr_eq(
        renderer.scene.graph.texture_streaming_layout(),
        &old_graph
    ));
    assert_eq!(
        renderer.scene.texture_streaming_graph_owners.len(),
        old_graph.writes().len()
    );
    let _ = capture::submit(no_render, context);
    assert_eq!(observation::firsts(renderer), [2, 3]);
    let fine = capture::converge(renderer, context, &near, [0, 0], "e83-fine-after-cancel");
    capture::reference(
        context,
        scene,
        assets,
        &near,
        MaterialTextureResidencyPolicy::Full,
        &fine,
        "e83-fine-after-cancel",
    );
    // 此时才从已有Full实际owner自动降级；第一帧迟滞保Full，后续真实降尾。
    let _ = capture::draw(renderer, context, far);
    assert_eq!(observation::firsts(renderer), [0, 0]);
    let down = capture::converge(renderer, context, far, [2, 3], "e83-downshift");
    capture::reference(
        context,
        scene,
        assets,
        far,
        MaterialTextureResidencyPolicy::MaxDimension(1),
        &down,
        "e83-downshift",
    );
    let fine = capture::converge(renderer, context, &near, [0, 0], "e83-second-upshift");
    (fine, held)
}
pub(super) fn replace(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
    near: &RenderCanvasRequest,
) {
    let old = capture::draw(renderer, context, near);
    let cache = renderer.scene.materials.as_ref().unwrap();
    let prior = cache.test_asset_texture_with_resource("stream-emissive");
    let old_directory = cache.texture_graph_layout().clone();
    assets
        .textures
        .iter_mut()
        .find(|t| t.key == "stream-emissive")
        .map(|t| *t = fixture::emissive(2))
        .unwrap();
    renderer.set_assets(assets);
    let install = capture::draw(renderer, context, near);
    let cache = renderer.scene.materials.as_ref().unwrap();
    let still = cache.test_asset_texture_with_resource("stream-emissive");
    assert_eq!(still.0, prior.0);
    assert!(still.1.same_allocation(&prior.1));
    assert_eq!(cache.texture_graph_layout(), &old_directory);
    assert!(renderer.material_texture_residency_status().pending);
    capture::equal("e83-new-source-still-old", &install, &old);
    // converge还必须核source revision，不能仅同first=0便把旧owner假称新版本。
    let mut facts = Vec::new();
    for step in 0..64 {
        let actual = capture::draw(renderer, context, near);
        facts.push(
            serde_json::json!({"step":step,"streaming":renderer.scene.texture_streaming_stats()}),
        );
        let directory = renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .texture_graph_layout();
        if directory
            .iter()
            .any(|t| t.key == "stream-emissive" && t.source_revision == 2)
            && !renderer.material_texture_residency_status().pending
        {
            observation::json("e83-source-revision-steps", serde_json::json!(facts));
            capture::reference(
                context,
                scene,
                assets,
                near,
                MaterialTextureResidencyPolicy::Full,
                &actual,
                "e83-new-source-ready",
            );
            observation::payload(renderer, context, assets, [0, 0], "e83-new-source-ready");
            assert_ne!(actual.rgba, old.rgba);
            return;
        }
    }
    observation::json("e83-source-revision-steps", serde_json::json!(facts));
    panic!("新同key完整来源在有界实际帧中未能完成")
}
