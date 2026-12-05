//! 同一综合的数值、真实Direct/Visible/Attributes消费者与严格回退门。
use super::*;
use crate::production::{MaterialTextureResidencyPolicy, RenderAlphaMode};

fn pair(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    request: &RenderCanvasRequest,
    label: &str,
    route: (SceneMsaaMode, bool, bool),
) -> ([capture::Capture; 2], Option<[[f64; 4]; 20]>) {
    let mut inputs = None;
    let frames = [SpecularAaMode::TextureFootprint, SpecularAaMode::Geometric].map(|mode| {
        let mut renderer = fixture::renderer(context, scene, assets, mode, route.0, route.1);
        let capture = capture::draw(
            &mut renderer,
            context,
            request,
            &format!("{label}-{mode:?}"),
        );
        if mode == SpecularAaMode::TextureFootprint && route.2 {
            inputs = Some(sampling_probe::read(
                &renderer,
                context,
                &format!("{label}-rgb-inputs"),
            ));
        }
        capture
    });
    (frames, inputs)
}

pub(super) fn direct(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let request = data::request(RenderCanvasProfile::Game);
    for (case, scale, nonorthogonal) in [(0, 1., false), (1, -2., true), (2, 0., true)] {
        let (scene, assets) = data::scene(payload, nonorthogonal, scale);
        let ([actual, reference], inputs) = pair(
            context,
            &scene,
            &assets,
            &request,
            &format!("e73-direct{case}"),
            (SceneMsaaMode::Disabled, false, true),
        );
        oracle::verify(
            &actual,
            &inputs.unwrap(),
            scale,
            nonorthogonal,
            &format!("e73-direct{case}-oracle"),
        );
        oracle::same_normals(&actual, &reference);
        if scale == 0. {
            capture::equal(&actual, &reference);
        } else {
            assert_ne!(
                actual.hdr, reference.hdr,
                "实际r必须消费在Main BRDF，不能只写Surface"
            );
            assert!(half::pixels(&actual.hdr)
                .iter()
                .any(|p| p[..3].iter().any(|v| *v > 0.)));
        }
    }
}

pub(super) fn compatibility(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    for case in 0..3 {
        let (mut scene, assets) = data::scene(payload, false, 1.);
        let profile = if case == 1 {
            RenderCanvasProfile::Cad
        } else {
            RenderCanvasProfile::Game
        };
        if case == 0 {
            // 实际UV跨度6texel超出4；合法材质保留，回到Geometric而不强LOD0。
            scene.objects[0].material.inline_textures.coordinates.normal =
                Some(TextureUvTransform {
                    scale: [3., 1.],
                    ..Default::default()
                });
        } else if case == 2 {
            scene.objects[0].material.inline_textures.normal = None;
        }
        let ([actual, reference], _) = pair(
            context,
            &scene,
            &assets,
            &data::request(profile),
            &format!("e73-fallback{case}"),
            (SceneMsaaMode::Disabled, false, false),
        );
        capture::equal(&actual, &reference);
    }
}

pub(super) fn visible_tail(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (mut scene, assets) = data::scene(payload, false, 1.);
    let material = &mut scene.objects[0].material;
    material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    material.inline_textures.coordinates.normal = Some(TextureUvTransform {
        tex_coord: 1,
        scale: [-1., 1.],
        offset: [0., 0.],
        rotation: 0.,
    });
    let request = data::request(RenderCanvasProfile::Game);
    let mut frames = Vec::new();
    for mode in [SpecularAaMode::TextureFootprint, SpecularAaMode::Geometric] {
        let mut renderer =
            fixture::renderer(context, &scene, &assets, mode, SceneMsaaMode::Msaa4x, true);
        renderer
            .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(16))
            .unwrap();
        frames.push(capture::draw(
            &mut renderer,
            context,
            &request,
            &format!("e73-visible4-tail-{mode:?}"),
        ));
        let diagnostics = renderer.diagnostics();
        assert!(diagnostics.visibility_buffer_memory.current_capacity_bytes > 0);
        assert!(
            diagnostics.work.indirect_indexed_draw_calls > 0,
            "此分支必须实际走GPU Visible而非仅设置bool"
        );
    }
    // 物理tail从作者mip2起全是同RGB，16tap差精确0；不能追索被裁源mip0的方差。
    capture::equal(&frames[0], &frames[1]);
}

pub(super) fn attributes(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    assert_eq!(
        context
            .device()
            .limits()
            .max_storage_buffers_per_shader_stage,
        0
    );
    let (scene, assets) = data::scene(payload, false, 1.);
    let mut renderer = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::TextureFootprint,
        SceneMsaaMode::Disabled,
        false,
    );
    let frame = capture::draw(
        &mut renderer,
        context,
        &data::request(RenderCanvasProfile::Game),
        "e73-attributes",
    );
    let inputs = sampling_probe::read(&renderer, context, "e73-attributes-rgb-inputs");
    oracle::verify(&frame, &inputs, 1., false, "e73-attributes-oracle");
}
