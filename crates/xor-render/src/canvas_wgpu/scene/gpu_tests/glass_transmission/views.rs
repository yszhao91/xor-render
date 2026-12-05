//! 裁剪视图隔离、NPOT实际mip链与4×Attributes完整真实路由。
use super::*;
pub(super) fn check(context: &Arc<GpuContext>) {
    let (scene, assets) = fixture::data();
    let mut r = fixture::renderer(
        context,
        &scene,
        &assets,
        fixture::config(SceneMsaaMode::Msaa4x, SpecularAaMode::Geometric),
    );
    let mut left = fixture::request();
    left.rect = PhysicalCanvasRect::new(0, 0, 24, 35);
    left.view_camera = Some(RenderViewCamera {
        camera: scene.camera.unwrap(),
        cut_revision: 1,
        visibility_distance: Default::default(),
    });
    let mut right = left.clone();
    right.id = "e78-right-clipped".into();
    right.rect = PhysicalCanvasRect::new(24, 0, 26, 35);
    let value = capture::draw(
        &mut r,
        context,
        &[left.clone(), right.clone()],
        "e78-clipped-4x-independent-backgrounds",
    );
    let owners = r.scene.test_glass_owners().unwrap();
    assert_eq!(owners.backgrounds.len(), 2);
    assert_eq!(owners.backgrounds[0][0].width(), 24);
    assert_eq!(owners.backgrounds[1][0].width(), 23);
    assert_ne!(owners.backgrounds[0][0], owners.backgrounds[1][0]);
    assert!(super::super::normal_moments::oracle::pixels(&value.hdr)
        .iter()
        .any(|p| p[0] > 0.));
    let attrs = super::super::shared_surface::fixture::context(true);
    let mut ar = fixture::renderer(
        &attrs,
        &scene,
        &assets,
        fixture::config(SceneMsaaMode::Msaa4x, SpecularAaMode::TextureFootprint),
    );
    let av = capture::draw(&mut ar, &attrs, &[left, right], "e78-attributes-4x-clipped");
    assert!(!ar.scene.pipelines.storage_instances);
    capture::equal(&av, &value);
    for alpha in [RenderAlphaMode::Mask, RenderAlphaMode::Blend] {
        let mut s = scene.clone();
        s.objects[0].material.inline_surface.alpha_mode = alpha;
        if alpha == RenderAlphaMode::Blend {
            s.objects[0].material.inline_surface.base_color[3] = 0.5;
        }
        let mut rr = fixture::renderer(
            context,
            &s,
            &assets,
            fixture::config(SceneMsaaMode::Disabled, SpecularAaMode::Disabled),
        );
        let v = capture::draw(
            &mut rr,
            context,
            &[fixture::request()],
            &format!("e78-authored-coverage-{alpha:?}"),
        );
        assert!(capture::center(&v.hdr)[0] > 0.);
        assert_eq!(
            rr.scene
                .mesh
                .batches
                .iter()
                .find(|b| b.material_key.glass())
                .unwrap()
                .material
                .surface
                .alpha_mode,
            alpha
        );
    }
}
