//! 独立光学值与真实双atlas；默认/CAD/直接光和发光不借Lightmap伪Ready。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
use crate::production::RenderLightmapAsset;
#[expect(
    clippy::too_many_arguments,
    reason = "一项综合合同复用同设备、同源和路线，不拆重复GPU场景"
)]
pub(super) fn run(
    r: &mut WgpuCanvasRenderer,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
    route: u32,
    storage: bool,
    msaa: bool,
) {
    let tag = format!("ind05-route{route}");
    let first = fixture::draw(r, d, q);
    fixture::save(&format!("{tag}-double-atlas"), &first);
    oracle::verify(&tag, &first);
    assert_eq!(r.diagnostics().lightmap.ready, 2);
    let memory = r.diagnostics().resident_texture_memory;
    assert_eq!(memory.current_asset_capacity_bytes, 32);
    assert!(memory.live_capacity_bytes >= memory.current_capacity_bytes);
    let mesh = &r.scene.mesh;
    assert_eq!(mesh.batches.len(), if storage { 1 } else { 2 });
    if storage {
        assert_eq!(r.diagnostics().resident_material_parameters, 2);
    } else {
        assert_eq!(mesh.material_parameters.len(), 2);
    }
    assert_ne!(
        fixture::parameters(r, 0).signature(),
        fixture::parameters(r, 1).signature()
    );
    for (i, id) in mesh.instance_objects.iter().enumerate() {
        let p = fixture::parameters(r, i);
        assert_eq!(p.optics[3], 1.);
        assert_eq!(
            p.lightmap_atlas,
            [
                0.5,
                1.,
                if id.as_deref() == Some("left") {
                    0.
                } else {
                    0.5
                },
                0.
            ]
        );
    }
    assert_eq!(r.scene.graph.lightmap_layout().samples.len(), 1);
    assert_eq!(
        r.scene
            .materials
            .as_ref()
            .unwrap()
            .test_lightmaps()
            .capacity_bytes,
        32
    );
    let warm = fixture::draw(r, d, q);
    fixture::equal(&format!("{tag}-warm"), &warm, &first);
    assert!(
        r.scene.graph.lightmap_layout().writes.is_empty(),
        "稳定图不能伪报新Copy"
    );
    // 不同真实bank必须资源分批；旧同图/同参数reference不能掩盖右侧绑定错误。
    let mut separate = assets.clone();
    let mut two = scene.clone();
    let original = &assets.lightmaps[0];
    let payload = xor_asset::LightmapPayload::from_rgba32f(
        2,
        2,
        vec![[1., 2., 16., 1.]; 4].into(),
        original.manifest().clone(),
        original.metadata().clone(),
        xor_asset::LightmapPayloadLimits::default(),
    )
    .unwrap();
    separate.lightmaps.push(
        RenderLightmapAsset::from_payload(
            "second-bake",
            1,
            payload,
            xor_asset::LightmapPayloadLimits::default(),
        )
        .unwrap(),
    );
    two.objects[1].lightmap.as_mut().unwrap().asset_key = "second-bake".into();
    r.set_assets(&separate);
    r.set_scene(&two);
    let banks = fixture::draw(r, d, q);
    fixture::equal(
        &format!("{tag}-separate-bank"),
        &banks,
        &fixture::reference(r, d, q, &two, &separate, msaa),
    );
    assert_eq!(r.scene.mesh.batches.len(), 2);
    assert_eq!(r.scene.graph.lightmap_layout().samples.len(), 2);
    assert_ne!(
        &banks.hdr[(32 * 64 + 48) * 8..(32 * 64 + 48) * 8 + 6],
        &first.hdr[(32 * 64 + 48) * 8..(32 * 64 + 48) * 8 + 6]
    );
    // 实际CAD请求保持原图；同Renderer回Game必须重新资格化，不能沿CAD的旧presence0。
    r.set_assets(assets);
    r.set_scene(scene);
    let mut request = target_budget::support::request([64; 2]);
    request.profile = crate::canvas::RenderCanvasProfile::Cad;
    let p = super::pending::encode(r, d, q, &[request.clone()]);
    let cad = p.submit(d, q);
    let mut plain = scene.clone();
    for o in &mut plain.objects {
        o.lightmap = None;
    }
    let mut reference = fixture::reference_renderer(r, d, &plain, assets, msaa);
    let p = super::pending::encode(&mut reference, d, q, &[request]);
    fixture::equal(&format!("{tag}-cad"), &cad, &p.submit(d, q));
    assert_eq!(r.diagnostics().lightmap.ready, 0);
    let game = fixture::draw(r, d, q);
    fixture::equal(&format!("{tag}-cad-to-game"), &game, &first);
    assert_eq!(r.diagnostics().lightmap.ready, 2);
    // 黑色E/π不删除直接照明/发光；与真正无binding原主图逐字节等价。
    let mut lit = scene.clone();
    let mut lit_assets = assets.clone();
    let mut light = CanvasSceneLight::new("real-direct", CanvasLightKind::Directional);
    light.direction = [0., 0., -1.];
    light.intensity = 4.;
    lit.lights = vec![light];
    for o in &mut lit.objects {
        o.material.inline_surface.emissive_color = [0.25, 0.125, 0.5];
        o.material.inline_surface.emissive_strength = 1.;
    }
    fixture::install(&mut lit, &mut lit_assets, 3, [[0., 0., 0., 1.]; 2]);
    r.set_assets(&lit_assets);
    r.set_scene(&lit);
    let a = fixture::draw(r, d, q);
    let mut no = lit.clone();
    for o in &mut no.objects {
        o.lightmap = None;
    }
    fixture::equal(
        &format!("{tag}-direct-emission"),
        &a,
        &fixture::reference(r, d, q, &no, &lit_assets, msaa),
    );
    assert!(a
        .hdr
        .as_chunks::<8>()
        .0
        .iter()
        .any(|p| p[..6].iter().any(|v| *v != 0)));
    // Unlit保作者HDR，整金属无baseDiffuse不伪称Ready。
    for unlit in [true, false] {
        let mut s = scene.clone();
        let mut a = assets.clone();
        for o in &mut s.objects {
            o.material.inline_surface.unlit = unlit;
            if !unlit {
                o.material.inline_surface.metallic = 1.;
            }
        }
        fixture::install(
            &mut s,
            &mut a,
            4 + u64::from(unlit),
            [[8., 4., 2., 1.], [2., 8., 4., 1.]],
        );
        r.set_assets(&a);
        r.set_scene(&s);
        let actual = fixture::draw(r, d, q);
        for o in &mut s.objects {
            o.lightmap = None;
        }
        fixture::equal(
            &format!("{tag}-no-diffuse-{unlit}"),
            &actual,
            &fixture::reference(r, d, q, &s, &a, msaa),
        );
        assert_eq!(r.diagnostics().lightmap.ready, 0);
        assert_eq!(r.diagnostics().lightmap.unsupported, 2);
    }
    // 为生命周期恢复原作者输入，不用上一个测试留下的不同scene证明。
    r.set_assets(assets);
    r.set_scene(scene);
    let restored = fixture::draw(r, d, q);
    fixture::equal(&format!("{tag}-restored"), &restored, &first);
}
