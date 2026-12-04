//! camera可见但不受方向照明的Opaque/纹理Mask独立投射。
use super::{fixture as f, *};

pub(super) fn verify(context: &Arc<GpuContext>, attributes: bool) {
    let (scene, assets) = input();
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Low,
        ..f::config()
    };
    let mut actual = f::renderer(context, &scene, &assets, config);
    let mut all_depth = None;
    let mut all_color = None;
    for caster in [u32::MAX, 1 << 31, 1 << 16, 0] {
        let mut changed = scene.clone();
        changed.lights[0].shadow_caster_mask = CanvasLayerMask::from_bits(caster);
        actual.set_scene(&changed);
        let image = f::draw(&mut actual, context);
        let label = format!("e51-shadow-attrs{attributes}-caster{caster:08x}");
        f::save(&label, &actual, &image);
        super::uniform_probe::verify(&actual, context, &changed, &label);
        let read = |renderer: &WgpuCanvasRenderer, suffix: &str| {
            super::super::geometry_paging::shadow_probe::read_with_coverage(
                renderer,
                context,
                &format!("{label}-{suffix}"),
                caster != 0,
            )
        };
        let depth = read(&actual, "actual");
        let mut filtered = changed.clone();
        filtered.lights[0].shadow_caster_mask = CanvasLayerMask::ALL;
        for object in &mut filtered.objects {
            object.cast_shadows &= object.lighting_layers.bits() & caster != 0;
        }
        let mut reference = f::renderer(context, &filtered, &assets, config);
        let expected = f::draw(&mut reference, context);
        f::equal(&label, &image, &expected);
        assert_eq!(
            actual.scene.lighting.light_view_projection,
            reference.scene.lighting.light_view_projection,
            "保留全部几何，fit不可变化"
        );
        assert_eq!(
            depth,
            read(&reference, "reference"),
            "真实Opaque/Mask深度匹配独立CPU投射资格"
        );
        if caster == u32::MAX {
            all_depth = Some(depth.clone());
            all_color = Some(image.hdr.clone());
        } else {
            assert_ne!(
                all_depth.as_ref().unwrap(),
                &depth,
                "每种caster掩码必须改变实际shadow"
            );
        }
        if caster == 0 {
            assert!(
                depth.iter().all(|&word| word == 1.0_f32.to_bits()),
                "casterNONE全部清图"
            );
            assert_ne!(
                all_color.as_ref().unwrap(),
                &image.hdr,
                "不受光caster仍须真正给receiver投影"
            );
        }
    }
}

fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::alpha_reference::fixture(false);
    let mut mask = scene.objects.remove(0);
    mask.id = "mask-unlit-caster".into();
    mask.position = [0.8, 0.0, 1.0];
    mask.scale = [0.4; 3];
    mask.lighting_layers = CanvasLayerMask::from_bits(1 << 16);
    mask.material.inline_surface.unlit = false;
    mask.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    mask.material.inline_surface.alpha_cutoff = 0.5;
    mask.material.inline_surface.double_sided = true;
    let mut opaque = CanvasSceneObject::new("opaque-unlit-caster", CanvasSceneShape::Cube);
    opaque.position = [-0.8, 0.0, 1.0];
    opaque.scale = [0.7; 3];
    opaque.lighting_layers = CanvasLayerMask::from_bits(1 << 31);
    let mut receiver = CanvasSceneObject::new("receiver", CanvasSceneShape::Cube);
    receiver.scale = [8.0, 8.0, 0.2];
    receiver.material.inline_surface.base_color = [0.8, 0.8, 0.8, 1.0];
    let mut anchor = CanvasSceneObject::new("bounds-anchor", CanvasSceneShape::Cube);
    anchor.position = [3.0, 3.0, 3.0];
    anchor.scale = [0.1; 3];
    anchor.cast_shadows = false;
    anchor.material.inline_surface.unlit = true;
    scene.objects = vec![receiver, anchor, opaque, mask];
    let camera = scene.camera.as_mut().unwrap();
    camera.cull_mask = CanvasLayerMask::ALL;
    camera.position = [0.0, 0.0, 8.0];
    camera.target = Some([0.0; 3]);
    camera.projection = CanvasProjection::Orthographic {
        vertical_size: 10.0,
        near: 0.1,
        far: 100.0,
    };
    let mut sun = CanvasSceneLight::new("caster-independent-sun", CanvasLightKind::Directional);
    sun.direction = [-0.4, -0.5, -1.0];
    sun.intensity = 10_000.0;
    sun.illumination_mask = CanvasLayerMask::from_bits(1);
    scene.lights = vec![sun];
    (scene, assets)
}
