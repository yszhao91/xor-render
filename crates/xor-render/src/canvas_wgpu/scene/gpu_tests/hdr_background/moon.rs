//! 实际项目纹理银行、不同纹理版本、负Z月相法线及多视图隔离共用生产帧。
use super::*;
use crate::canvas_scene::{CanvasAtmosphere, CanvasMoonTextures};
use crate::production::{RenderTextureAsset, RenderTextureMip};

fn assets(
    keys: &CanvasMoonTextures,
    revision: u64,
    color: [u8; 4],
    normal: [u8; 4],
) -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        textures: keys
            .texture_roles()
            .into_iter()
            .zip([color, normal])
            .map(|((key, recipe), rgba)| RenderTextureAsset {
                key: key.into(),
                revision,
                srgb: key == keys.color,
                mip_provenance: Some(xor_asset::TextureMipProvenance::for_recipe(recipe).unwrap()),
                cooked_bc7: None,
                mips: vec![RenderTextureMip {
                    width: 1,
                    height: 1,
                    rgba8: rgba.to_vec().into(),
                }],
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn moon_requires_both_cooked_roles_only_for_active_weather() {
    let keys = CanvasMoonTextures {
        color: "moon-color".into(),
        phase_normal: "moon-phase".into(),
    };
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.moon_textures = Some(std::sync::Arc::new(keys.clone()));
    let mut source = assets(&keys, 1, [128; 4], [255; 4]);
    let mut bad = source.clone();
    bad.textures[1].srgb = true;
    let validate = crate::production::validate_render_scene_assets;
    assert!(validate(&scene, &RenderAssetSnapshot::default()).is_ok());
    scene.environment.atmosphere = Some(CanvasAtmosphere::default());
    assert!(validate(&scene, &source).is_ok());
    assert!(validate(&scene, &bad).is_err());
    source.textures.truncate(1);
    assert_eq!(
        validate(&scene, &source).unwrap_err().key,
        keys.phase_normal
    );
    scene.environment.mode = EnvironmentMode::Disabled;
    assert!(validate(&scene, &source).is_ok());
}

#[test]
#[ignore = "真实GPU：月面颜色、线性相位法线、独立视图与在途纹理版本"]
fn lunar_color_and_phase_normal_follow_cooked_roles_through_hdr_and_inflight_frames() {
    let context = super::super::data_layers::fixture::context(true);
    let keys = CanvasMoonTextures {
        color: "moon-color".into(),
        phase_normal: "moon-phase".into(),
    };
    let mut scene = CanvasSceneSnapshot::default();
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let moon = [0., k, -k];
    scene.environment.atmosphere = Some(CanvasAtmosphere {
        sun_direction_world: moon.map(|x| -x),
        moon_direction_world: moon,
        moon_illuminated_fraction: 1.,
        cloud_coverage: 0.,
        ..Default::default()
    });
    scene.environment.moon_textures = Some(std::sync::Arc::new(keys.clone()));
    let original = assets(&keys, 1, [190, 32, 12, 255], [128, 128, 0, 255]);
    let mut r = fixture::renderer(&context, &scene, &original);
    let mut views = fixture::views();
    views[1].view_camera.as_mut().unwrap().camera = fixture::camera(moon, true);
    // 暖机后只差一个真实月面PSO。额度不足时不能发布新程序或替换在途旧帧。
    scene.environment.moon_textures = None;
    r.set_scene(&scene);
    let baseline = fixture::draw(&mut r, &context, &views, "moon-budget-baseline");
    let before = r.diagnostics().scene_programs.prepared_pipelines;
    r.scene.config.scene_optional_pipeline_limit = before;
    let pending_old = fixture::encode(&mut r, &context, &views);
    scene.environment.moon_textures = Some(std::sync::Arc::new(keys.clone()));
    r.set_scene(&scene);
    let denied = super::super::scene_msaa::fixture::encode(
        &mut r,
        &context,
        fixture::EXTENT,
        &views,
        1,
        true,
        true,
    );
    assert!(
        matches!(denied,Err(crate::canvas_wgpu::CanvasRenderError::SceneProgramBudgetExceeded{
        prepared_pipelines,requested_pipelines:1,max_pipelines
    }) if prepared_pipelines==before && max_pipelines==before)
    );
    assert!(r.scene.pipelines.moon.is_none() && r.scene.moon_bindings.is_none());
    assert_eq!(pending_old.submit(&context).hdr, baseline.hdr);
    r.scene.config.scene_optional_pipeline_limit = before + 1;
    let a = fixture::encode(&mut r, &context, &views);
    assert_eq!(
        r.diagnostics().scene_programs.prepared_pipelines,
        before + 1
    );
    let next = assets(&keys, 2, [12, 32, 190, 255], [128, 128, 0, 0]);
    r.set_assets(&next);
    let b = fixture::encode(&mut r, &context, &views);
    let a = a.submit(&context);
    let b = b.submit(&context);
    let red = reference::pixel(&a.hdr, 24, 16);
    let blue = reference::pixel(&b.hdr, 24, 16);
    assert!(
        red[0] > 5. * red[2] && blue[2] > 5. * blue[0],
        "旧新命令应持有各自月色：{red:?} / {blue:?}"
    );
    assert_eq!(
        reference::pixel(&a.hdr, 40, 16),
        reference::pixel(&b.hdr, 40, 16)
    );
    // 保持颜色与天体不动，只反转原始相位法线，错误重建+Z或误用sRGB都会暴露。
    r.set_assets(&assets(&keys, 3, [12, 32, 190, 255], [128, 128, 255, 255]));
    let inverted = fixture::draw(&mut r, &context, &views, "moon-inverted-phase");
    let shadow = reference::pixel(&inverted.hdr, 24, 16);
    assert!(
        blue[2] > shadow[2] * 8.,
        "月相法线没有控制受光面：{blue:?}/{shadow:?}"
    );
    scene.environment.moon_textures = None;
    r.set_scene(&scene);
    let analytic = fixture::draw(&mut r, &context, &views, "moon-analytic-fallback");
    let white = reference::pixel(&analytic.hdr, 24, 16);
    assert!(
        white[0] > blue[0] * 4. && white[2] > 0.004,
        "无资源作者应恢复解析月面"
    );
    // 固定星表样点：观察一颗明亮恒星，透明月面保留星光、黑色不透明月面遮住星。
    let star = [0.10597732, 0.55388147, -0.8258233];
    views[1].view_camera.as_mut().unwrap().camera = fixture::camera(star, true);
    let atmosphere = scene.environment.atmosphere.as_mut().unwrap();
    atmosphere.moon_direction_world = star;
    atmosphere.sun_direction_world = star.map(|x| -x);
    atmosphere.moon_illuminated_fraction = 0.;
    scene.environment.moon_textures = Some(std::sync::Arc::new(keys.clone()));
    r.set_scene(&scene);
    r.set_assets(&assets(&keys, 4, [0, 0, 0, 0], [128, 128, 0, 255]));
    let open = fixture::draw(&mut r, &context, &views, "moon-stars-through-alpha");
    r.set_assets(&assets(&keys, 5, [0, 0, 0, 255], [128, 128, 0, 255]));
    let occulted = fixture::draw(&mut r, &context, &views, "moon-occults-star");
    let unmasked = reference::pixel(&open.hdr, 24, 16);
    let masked = reference::pixel(&occulted.hdr, 24, 16);
    assert!(
        unmasked[2] > masked[2] + 0.003,
        "月球实体必须遮挡后方亮星: {unmasked:?} / {masked:?}"
    );
}
