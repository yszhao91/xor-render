//! 一次综合里覆盖真正作者normal.scale、冷侧载、UV/tail、MSAA和Direct/IBL消费。
use super::*;
pub(super) fn values(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let request = fixture::request(EXTENT, RenderCanvasProfile::Game);
    for (index, scale) in [1., -1., 2., 0.].into_iter().enumerate() {
        let (mut scene, assets) = fixture::data(payload);
        scene.objects[0].material.inline_surface.normal_scale = scale;
        let mut renderer = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::GeometricAndTexture,
            SceneMsaaMode::Disabled,
            false,
        );
        let frame = capture::draw(
            &mut renderer,
            context,
            &request,
            &format!("e72-scale{index}-actual"),
        );
        oracle::roughness(&frame, scale, &format!("e72-scale{index}-oracle"));
        let mut old = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Geometric,
            SceneMsaaMode::Disabled,
            false,
        );
        let old = capture::draw(
            &mut old,
            context,
            &request,
            &format!("e72-scale{index}-geometric"),
        );
        oracle::same_normals(&frame, &old);
        if scale == 0. {
            capture::equal(&frame, &old);
        } else {
            assert_ne!(frame.hdr, old.hdr);
        }
    }
    let (mut scene, assets) = fixture::data(payload);
    let material = &mut scene.objects[0].material;
    material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    material.inline_textures.coordinates.normal = Some(TextureUvTransform {
        tex_coord: 1,
        offset: [0.125, -0.25],
        rotation: 0.3,
        scale: [-1., 0.6],
    });
    let mut actual = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::GeometricAndTexture,
        SceneMsaaMode::Msaa4x,
        true,
    );
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(32))
        .unwrap();
    let actual = capture::draw(
        &mut actual,
        context,
        &request,
        "e72-uv1-mirror-visible4-tail-actual",
    );
    oracle::roughness(&actual, 1., "e72-uv1-mirror-visible4-tail-oracle");
    let mut reference = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Geometric,
        SceneMsaaMode::Msaa4x,
        true,
    );
    reference
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(32))
        .unwrap();
    let reference = capture::draw(
        &mut reference,
        context,
        &request,
        "e72-uv1-mirror-visible4-tail-geometric",
    );
    oracle::same_normals(&actual, &reference);
    assert_ne!(actual.hdr, reference.hdr);
}
pub(super) fn compatibility(
    context: &Arc<GpuContext>,
    payload: &xor_asset::TexturePayload,
    constant: &xor_asset::TexturePayload,
) {
    for case in 0..3 {
        let (scene, mut assets) = fixture::data(if case == 1 { constant } else { payload });
        if case == 0 {
            assets.normal_statistics.clear();
        }
        let profile = if case == 2 {
            RenderCanvasProfile::Cad
        } else {
            RenderCanvasProfile::Game
        };
        let request = fixture::request(EXTENT, profile);
        let mut frames = Vec::new();
        for mode in [
            SpecularAaMode::Geometric,
            SpecularAaMode::GeometricAndTexture,
        ] {
            let mut renderer = fixture::renderer(
                context,
                &scene,
                &assets,
                mode,
                SceneMsaaMode::Disabled,
                false,
            );
            frames.push(capture::draw(
                &mut renderer,
                context,
                &request,
                &format!("e72-compat{case}-{mode:?}"),
            ));
        }
        capture::equal(&frames[1], &frames[0]);
    }
}
pub(super) fn attributes(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    assert_eq!(
        context
            .device()
            .limits()
            .max_storage_buffers_per_shader_stage,
        0
    );
    let (scene, assets) = fixture::data(payload);
    let mut renderer = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::GeometricAndTexture,
        SceneMsaaMode::Disabled,
        false,
    );
    let result = capture::draw(
        &mut renderer,
        context,
        &fixture::request(EXTENT, RenderCanvasProfile::Game),
        "e72-attributes-actual",
    );
    oracle::roughness(&result, 1., "e72-attributes-oracle");
}
