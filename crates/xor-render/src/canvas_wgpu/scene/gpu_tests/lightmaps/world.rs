//! 只借公开f64世界入口与唯一capture；相同局部f32并不能冒充相同bake来源。
use super::*;
use crate::{
    canvas_world::{CanvasWorldFrame, CanvasWorldSceneSnapshot},
    production::RenderLightmapAsset,
};
fn world(local: &CanvasSceneSnapshot, origin: [f64; 3]) -> CanvasWorldSceneSnapshot {
    let at = |p: [f32; 3]| std::array::from_fn(|i| origin[i] + f64::from(p[i]));
    CanvasWorldSceneSnapshot {
        terrain_bindings: Vec::new(),
        particle_emitters: Vec::new(),
        objects: local
            .objects
            .iter()
            .map(|o| {
                o.clone()
                    .with_coordinates(at(o.position), o.pick_path.iter().map(|p| at(*p)).collect())
            })
            .collect(),
        lights: local
            .lights
            .iter()
            .map(|l| l.clone().with_position(at(l.position)))
            .collect(),
        camera: local
            .camera
            .map(|c| c.with_coordinates(at(c.position), c.target.map(at))),
        environment: local.environment.clone(),
        hlod_groups: local.hlod_groups.clone(),
        reflection_probes: local
            .reflection_probes
            .iter()
            .map(|p| p.clone().with_position(at(p.position)))
            .collect(),
    }
}
pub(super) fn run(d: &wgpu::Device, q: &wgpu::Queue) {
    let (local, mut assets) = fixture::data();
    let origin = [100_000., -100_000., 100_000.];
    let mut source = world(&local, origin);
    let proof = crate::canvas_scene::capture_lightmap_bake_source(&source, &assets)
        .unwrap()
        .proof;
    let original = &assets.lightmaps[0];
    let mut manifest = original.manifest().clone();
    manifest.source_proof = proof;
    let payload = xor_asset::LightmapPayload::from_rgba32f(
        original.width(),
        original.height(),
        std::sync::Arc::from(original.rgba32f()),
        manifest.clone(),
        original.metadata().clone(),
        xor_asset::LightmapPayloadLimits::default(),
    )
    .unwrap();
    let actual = RenderLightmapAsset::from_payload(
        "external-bake",
        1,
        payload,
        xor_asset::LightmapPayloadLimits::default(),
    )
    .unwrap();
    for o in &mut source.objects {
        o.lightmap = Some(
            crate::canvas_scene::CanvasLightmapBinding::from_manifest(
                actual.key(),
                &manifest,
                &o.id,
            )
            .unwrap(),
        );
    }
    assets.lightmaps = vec![actual];
    let mut r = fixture::renderer(d, &local, &assets, false);
    let frame = CanvasWorldFrame::new(origin, 1e-6).unwrap();
    r.set_world_scene(&source, frame).unwrap();
    let first = fixture::draw(&mut r, d, q);
    assert_eq!(r.diagnostics().lightmap.ready, 2);
    oracle::verify("ind05-world100km", &first);
    let before = r
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_lightmaps()
        .bindings["external-bake"]
        .2
        .clone();
    let shifted = CanvasWorldFrame::new([origin[0] + 0.125, origin[1], origin[2]], 1e-6).unwrap();
    r.set_world_scene(&source, shifted).unwrap();
    let rebased = fixture::draw(&mut r, d, q);
    fixture::equal("ind05-world-rebase", &rebased, &first);
    assert_eq!(r.diagnostics().lightmap.ready, 2);
    assert!(r
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_lightmaps()
        .bindings["external-bake"]
        .2
        .lease
        .same_allocation(&before.lease));
    // f64变化小于局部f32半ULP，但真实作者来源不同，旧receipt必须失效。
    let old_local = shifted.localize(&source).unwrap();
    source.objects[0].position[0] += 1e-9;
    assert_eq!(shifted.localize(&source).unwrap(), old_local);
    let next = crate::canvas_scene::capture_lightmap_bake_source(&source, &assets)
        .unwrap()
        .proof;
    assert_ne!(proof, next);
    assert!(r.set_world_scene(&source, shifted).unwrap());
    let stale = fixture::draw(&mut r, d, q);
    assert_eq!(r.diagnostics().lightmap.ready, 0);
    assert_eq!(r.diagnostics().lightmap.stale, 2);
    assert_ne!(stale.hdr, rebased.hdr);
    let mut without = shifted.localize(&source).unwrap();
    for o in &mut without.objects {
        o.lightmap = None;
    }
    fixture::equal(
        "ind05-world-receipt-stale",
        &stale,
        &fixture::fresh(d, q, &without, &assets, false),
    );
}
