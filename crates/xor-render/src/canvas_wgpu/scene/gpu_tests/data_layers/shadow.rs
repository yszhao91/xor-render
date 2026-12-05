//! 可见接收体固定包围盒；隐藏Opaque/纹理Mask caster与物理移除参考逐字比较。
use super::*;
use crate::canvas_scene::{CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneLight};
use crate::production::RenderAlphaMode;

#[test]
#[ignore = "真实GPU：Storage/Attributes全u32层隐藏Opaque/Mask阴影，实际Shadow与HDR匹配移除参考"]
fn data_layers_hidden_shadow_casters_match_removed_and_zero_clears_real_depth() {
    let (scene, assets) = input();
    let mut removed = scene.clone();
    removed
        .objects
        .retain(|object| object.layers.bits() & 1 != 0);
    let mut all = scene.clone();
    fixture::mask(&mut all, u32::MAX);
    for attributes in [false, true] {
        let context = fixture::context(attributes);
        let config = ProductionRendererConfig {
            gpu_visibility: false,
            gpu_mesh_lod: false,
            shadow_quality: ShadowQuality::Low,
            ..fixture::config()
        };
        let mut actual = fixture::renderer(&context, &scene, &assets, config);
        let mut reference = fixture::renderer(&context, &removed, &assets, config);
        let masked = fixture::draw(&mut actual, &context);
        let expected = fixture::draw(&mut reference, &context);
        let label = format!("e49-layers-shadow-attributes{attributes}");
        fixture::equal(&label, &masked, &expected);
        // 参考物理移除不改变shadow fitting输入，避免将不同投影误认为筛选错误。
        assert_eq!(
            actual.scene.lighting.light_view_projection,
            reference.scene.lighting.light_view_projection
        );
        let read = |renderer: &WgpuCanvasRenderer, suffix: &str, coverage: bool| {
            super::super::geometry_paging::shadow_probe::read_with_coverage(
                renderer,
                &context,
                &format!("{label}-{suffix}"),
                coverage,
            )
        };
        let hidden_depth = read(&actual, "hidden-shadow", true);
        let removed_depth = read(&reference, "removed-shadow", true);
        assert_eq!(
            hidden_depth, removed_depth,
            "隐藏Opaque和纹理Mask均不能写阴影深度"
        );
        let mut unmasked = fixture::renderer(&context, &all, &assets, config);
        let all_color = fixture::draw(&mut unmasked, &context);
        let all_depth = read(&unmasked, "all-shadow", true);
        assert_ne!(hidden_depth, all_depth, "caster必须实际影响阴影参考");
        assert_ne!(masked.hdr, all_color.hdr, "隐藏caster必须实际影响主图参考");
        fixture::save(&format!("{label}-hidden"), &actual, &masked);
        fixture::save(&format!("{label}-all"), &unmasked, &all_color);
        let mut zero = scene.clone();
        fixture::mask(&mut zero, 0);
        actual.set_scene(&zero);
        let empty = fixture::draw(&mut actual, &context);
        fixture::save(&format!("{label}-zero"), &actual, &empty);
        assert!(read(&actual, "zero-shadow", false)
            .iter()
            .all(|&word| word == 1.0_f32.to_bits()));
        let mut removed_all = zero.clone();
        removed_all.objects.clear();
        let mut reference = fixture::renderer(&context, &removed_all, &assets, config);
        let clear = fixture::draw(&mut reference, &context);
        fixture::equal(&format!("{label}-zero"), &empty, &clear);
    }
}

fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::alpha_reference::fixture(false);
    let mut mask = scene.objects.remove(0);
    mask.id = "hidden-mask-caster".into();
    mask.layers = CanvasLayerMask::from_bits(1 << 31);
    mask.position = [0.8, 0.0, 1.0];
    mask.scale = [0.4; 3];
    mask.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    mask.material.inline_surface.alpha_cutoff = 0.5;
    mask.material.inline_surface.double_sided = true;
    let mut opaque = CanvasSceneObject::new("hidden-opaque-caster", CanvasSceneShape::Cube);
    opaque.layers = CanvasLayerMask::from_bits(1 << 31);
    opaque.position = [-0.8, 0.0, 1.0];
    opaque.scale = [0.7; 3];
    let mut receiver = CanvasSceneObject::new("visible-receiver", CanvasSceneShape::Cube);
    receiver.scale = [8.0, 8.0, 0.2];
    receiver.material.inline_surface.base_color = [0.8, 0.8, 0.8, 1.0];
    let mut anchor = CanvasSceneObject::new("bounds-anchor", CanvasSceneShape::Cube);
    anchor.position = [3.0, 3.0, 3.0];
    anchor.scale = [0.1; 3];
    anchor.cast_shadows = false;
    anchor.material.inline_surface.unlit = true;
    scene.objects = vec![receiver, anchor, opaque, mask];
    let camera = scene.camera.as_mut().unwrap();
    camera.position = [0.0, 0.0, 8.0];
    camera.target = Some([0.0; 3]);
    camera.projection = CanvasProjection::Orthographic {
        vertical_size: 10.0,
        near: 0.1,
        far: 100.0,
    };
    fixture::mask(&mut scene, 1);
    let mut sun = CanvasSceneLight::new("layers-sun", CanvasLightKind::Directional);
    sun.direction = [-0.4, -0.5, -1.0];
    sun.intensity = 10_000.0;
    scene.lights = vec![sun];
    (scene, assets)
}
