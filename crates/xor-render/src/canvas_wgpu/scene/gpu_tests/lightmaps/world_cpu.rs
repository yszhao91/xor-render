//! 新联合入口真实消费 f64 烘焙证明；量化后相同不代表作者源相同。
use super::*;
use crate::{
    canvas_scene::{capture_lightmap_bake_source, CanvasGizmoMode, CanvasLightmapBinding},
    canvas_world::{CanvasWorldFrame, CanvasWorldSceneSnapshot},
    production::{RenderAssetSnapshot, RenderLightmapAsset},
};
use std::sync::{atomic::AtomicBool, Arc};

#[test]
#[ignore = "真实GPU：世界CPU候选两接收体Lightmap Ready、跨原点、亚f32变化证明拒绝及目录容量原子性"]
fn world_cpu_lightmap_keeps_f64_proof_and_rejects_quantized_alias() {
    let context = super::super::shared_surface::fixture::context_with_sampled_limit(false, 32);
    let (local, original_assets) = fixture::data();
    let mut actual = fixture::renderer_context(&context, &local, &original_assets, false);
    actual.set_gizmo_mode(CanvasGizmoMode::Hidden);
    let baseline = fixture::draw(&mut actual, context.device(), context.queue());
    assert_eq!(actual.diagnostics().lightmap.ready, 2);

    let origin = [100_000., -100_000., 100_000.];
    let frame = CanvasWorldFrame::new(origin, 1e-6).unwrap();
    let (source, assets) = bind_world(&local, original_assets, origin);
    let profile = actual
        .scene_cpu_profile()
        .unwrap()
        .for_request(CanvasGizmoMode::Hidden, frame);
    let (p, s, a) = (profile.clone(), source.clone(), assets.clone());
    let prepared = std::thread::spawn(move || p.prepare_world(&s, &a, &AtomicBool::new(false)))
        .join()
        .unwrap()
        .unwrap();
    actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &source, &assets, frame)
        .unwrap();
    let first = fixture::draw(&mut actual, context.device(), context.queue());
    assert_eq!(actual.diagnostics().lightmap.ready, 2);
    assert_eq!(actual.diagnostics().lightmap.unsupported, 0);
    assert_eq!(actual.world_frame(), frame);
    oracle::verify("world-cpu-lightmap-ready", &first);
    fixture::equal("world-cpu-lightmap-local-reference", &first, &baseline);

    let shifted = CanvasWorldFrame::new([origin[0] + 0.125, origin[1], origin[2]], 1e-6).unwrap();
    let shifted_profile = profile.for_request(CanvasGizmoMode::Hidden, shifted);
    let prepared = shifted_profile
        .prepare_world(&source, &assets, &AtomicBool::new(false))
        .unwrap();
    actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &source, &assets, shifted)
        .unwrap();
    let rebased = fixture::draw(&mut actual, context.device(), context.queue());
    assert_eq!(actual.world_frame(), shifted);
    assert_eq!(actual.diagnostics().lightmap.ready, 2);
    fixture::equal("world-cpu-lightmap-rebased", &rebased, &first);

    let old_local = actual.scene_snapshot().clone();
    let old_camera = actual.camera_state();
    let old_revision = actual.scene_revision();
    let old_dirty = actual.scene_dirty;
    let old_proof = actual.lightmap_source.proof;
    let quota = shifted_profile.owner.budget.clone();
    let retained = quota.used_bytes();
    let mut alias = source.clone();
    alias.objects[0].position[0] += 1e-9;
    assert_eq!(shifted.localize(&alias).unwrap(), old_local);
    assert_ne!(
        capture_lightmap_bake_source(&alias, &assets).unwrap().proof,
        old_proof.unwrap()
    );
    let prepared = shifted_profile
        .prepare_world(&source, &assets, &AtomicBool::new(false))
        .unwrap();
    let error = actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &alias, &assets, shifted)
        .unwrap_err();
    assert!(
        error.to_string().contains("候选静态GI证明"),
        "必须由f64证明拒绝：{error}"
    );
    eprintln!("预期负控：亚f32作者变化拒绝旧候选：{error}");
    assert_eq!(quota.used_bytes(), retained);
    assert_eq!(actual.scene_snapshot(), &old_local);
    assert_eq!(actual.asset_snapshot, assets);
    assert_eq!(actual.world_frame(), shifted);
    assert_eq!(actual.camera_state(), old_camera);
    assert_eq!(actual.scene_revision(), old_revision);
    assert_eq!(actual.scene_dirty, old_dirty);
    assert_eq!(actual.lightmap_source.proof, old_proof);

    // 原Visibility账本同时承担世界证明目录；不足时不允许提前换原点或丢旧证明。
    let prepared = shifted_profile
        .prepare_world(&source, &assets, &AtomicBool::new(false))
        .unwrap();
    let budget = actual.scene.visibility_budget.clone();
    let before = budget.used_bytes();
    let mut reservation = budget.reserve(budget.limit_bytes() - before).unwrap();
    let held = reservation.lease(reservation.remaining_bytes()).unwrap();
    drop(reservation);
    let error = actual
        .install_prepared_world_scene_cpu_with_sources(prepared, &source, &assets, shifted)
        .unwrap_err();
    eprintln!("预期负控：世界静态GI目录容量不足：{error}");
    assert_eq!(budget.used_bytes(), budget.limit_bytes());
    assert_eq!(actual.scene_snapshot(), &old_local);
    assert_eq!(actual.asset_snapshot, assets);
    assert_eq!(actual.world_frame(), shifted);
    assert_eq!(actual.scene_revision(), old_revision);
    assert_eq!(actual.lightmap_source.proof, old_proof);
    drop(held);
    assert_eq!(budget.used_bytes(), before);
    assert_eq!(quota.used_bytes(), retained);
    let final_frame = fixture::draw(&mut actual, context.device(), context.queue());
    assert_eq!(actual.diagnostics().lightmap.ready, 2);
    fixture::equal(
        "world-cpu-lightmap-refusals-preserve-frame",
        &final_frame,
        &rebased,
    );
}

fn bind_world(
    local: &CanvasSceneSnapshot,
    mut assets: RenderAssetSnapshot,
    origin: [f64; 3],
) -> (CanvasWorldSceneSnapshot, RenderAssetSnapshot) {
    let at = |p: [f32; 3]| std::array::from_fn(|i| origin[i] + f64::from(p[i]));
    let mut source = CanvasWorldSceneSnapshot {
        objects: local
            .objects
            .iter()
            .map(|o| {
                o.clone().with_coordinates(
                    at(o.position),
                    o.pick_path.iter().copied().map(at).collect(),
                )
            })
            .collect(),
        camera: local
            .camera
            .map(|c| c.with_coordinates(at(c.position), c.target.map(at))),
        environment: local.environment.clone(),
        ..Default::default()
    };
    let proof = capture_lightmap_bake_source(&source, &assets)
        .unwrap()
        .proof;
    let original = &assets.lightmaps[0];
    let mut manifest = original.manifest().clone();
    manifest.source_proof = proof;
    let payload = xor_asset::LightmapPayload::from_rgba32f(
        original.width(),
        original.height(),
        Arc::from(original.rgba32f()),
        manifest.clone(),
        original.metadata().clone(),
        xor_asset::LightmapPayloadLimits::default(),
    )
    .unwrap();
    // 同key的真实证明变更提升revision，不能复用旧已提交资产身份。
    let asset = RenderLightmapAsset::from_payload(
        "external-bake",
        2,
        payload,
        xor_asset::LightmapPayloadLimits::default(),
    )
    .unwrap();
    for object in &mut source.objects {
        object.lightmap =
            Some(CanvasLightmapBinding::from_manifest(asset.key(), &manifest, &object.id).unwrap());
    }
    assets.lightmaps = vec![asset];
    (source, assets)
}
