//! 原4族的实际两图版本，Storage混scalar仍同批；Direct/Visible/HISM逐字节同图。
use super::super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests::specular_lighting) fn storage(
    context: &Arc<GpuContext>,
    payload: &xor_asset::TexturePayload,
) {
    for (coated, quality) in [
        (false, SpecularAaMode::Disabled),
        (false, SpecularAaMode::GeometricAndTexture),
        (true, SpecularAaMode::Disabled),
        (true, SpecularAaMode::GeometricAndTexture),
    ] {
        let (mut scene, mut assets) = data::data(payload);
        if !coated {
            scene.objects[0].material.inline_surface.clearcoat = None;
            scene.objects[0].material.inline_textures.clearcoat = None;
        }
        let mut point = CanvasSceneLight::new("specular-real-point", CanvasLightKind::Point);
        point.position = [0., 0., 2.];
        point.range = 5.;
        point.intensity = 100.;
        scene.lights.push(point);
        let mut spot = CanvasSceneLight::new("specular-real-spot", CanvasLightKind::Spot);
        spot.position = [0.5, 0., 2.];
        spot.direction = [0., 0., -1.];
        spot.range = 5.;
        spot.intensity = 300.;
        scene.lights.push(spot);
        // 超过原四灯Uniform门，强制真正Forward+灯表/候选/FS消费，保持Point/Spot两型。
        for index in 0..3 {
            let mut extra = scene.lights[1].clone();
            extra.id = format!("specular-table-point-{index}");
            extra.position[0] = 0.1 * (index + 1) as f32;
            scene.lights.push(extra);
        }
        scene.objects[0].material.inline_surface.alpha_mode =
            crate::production::RenderAlphaMode::Mask;
        scene.objects[0].material.inline_textures.base_color = Some("actual-mask-source".into());
        assets.textures.push(data::texture(
            "actual-mask-source",
            true,
            vec![
                255, 255, 255, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0,
            ],
            2,
            2,
        ));
        let mut blend = scene.objects[0].clone();
        blend.id = "specular-actual-blend".into();
        blend.position[2] = 0.1;
        blend.material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Blend;
        blend.material.inline_surface.base_color[3] = 0.3;
        scene.objects.push(blend);
        let request = data::request();
        let requests = [request.clone()];
        let mut direct = data::renderer(
            context,
            &scene,
            &assets,
            local_config(quality, false, SceneMsaaMode::Disabled),
        );
        let actual = capture::draw(
            &mut direct,
            context,
            &requests,
            &format!("e77-coat{coated}-{quality:?}-direct"),
        );
        assert_eq!(
            direct.scene.pipelines.specular_pipeline_count(),
            8,
            "一个Direct4+Blend4真实族"
        );
        assert_eq!(direct.diagnostics().local_lighting.source_local_lights, 5);
        assert!(direct.diagnostics().local_lighting.forward_plus);
        assert!(direct.diagnostics().local_lighting.compute_dispatches > 0);
        let cache = direct.scene.materials.as_ref().unwrap();
        assert_eq!(cache.test_specular_owners().len(), 1);
        assert_eq!(cache.test_specular_owners()[0].0.size(), 128);
        assert!(Arc::ptr_eq(
            cache.specular_layout(),
            &direct.scene.graph.material_layout().specular_sampling
        ));
        let mut plain = scene.clone();
        for object in &mut plain.objects {
            object.material.inline_textures.specular = None;
        }
        let mut baseline = data::renderer(
            context,
            &plain,
            &assets,
            local_config(quality, false, SceneMsaaMode::Disabled),
        );
        let off = capture::draw(
            &mut baseline,
            context,
            &requests,
            &format!("e77-coat{coated}-{quality:?}-scalar"),
        );
        assert_ne!(actual.hdr, off.hdr, "两张实际作者图必须影响HDR");
        assert_eq!(actual.normal, off.normal, "Surface仍是base N/r");
        assert_eq!(baseline.scene.pipelines.specular_pipeline_count(), 0);
        assert!(baseline
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_specular_owners()
            .is_empty());
        let mut visible = data::renderer(
            context,
            &scene,
            &assets,
            local_config(quality, true, SceneMsaaMode::Disabled),
        );
        let indirect = capture::draw(
            &mut visible,
            context,
            &requests,
            &format!("e77-coat{coated}-{quality:?}-count"),
        );
        capture::equal(&actual, &indirect);
        match context.indexed_indirect_count_support().reason() {
            xor_gpu::IndexedIndirectCountReason::Supported => {
                assert!(visible.diagnostics().capabilities.gpu_multi_draw_count);
                assert!(
                    visible
                        .diagnostics()
                        .work
                        .multi_draw_indexed_indirect_count_calls
                        > 0,
                    "已获准的两个原bin必须真实Count消费"
                );
            }
            xor_gpu::IndexedIndirectCountReason::Dx12FirstInstanceUnavailable => {
                assert_eq!(context.adapter().get_info().backend, wgpu::Backend::Dx12);
                assert!(!visible.diagnostics().capabilities.gpu_multi_draw_count);
                assert!(visible.diagnostics().work.multi_draw_indexed_indirect_calls > 0);
                assert_eq!(
                    visible
                        .diagnostics()
                        .work
                        .multi_draw_indexed_indirect_count_calls,
                    0
                );
            }
            reason => panic!("本专项出现未经预计的Count准入原因：{reason:?}"),
        }
        assert_eq!(
            visible
                .scene
                .mesh
                .batches
                .iter()
                .filter(
                    |b| b.material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend
                )
                .count(),
            2
        );
        let mut hidden = scene.objects[0].clone();
        hidden.id = "specular-hism-hidden".into();
        hidden.position[0] = 10000.;
        let mut spatial_scene = scene.clone();
        spatial_scene.objects.push(hidden);
        let mut config = local_config(quality, true, SceneMsaaMode::Disabled);
        config.gpu_spatial_visibility = true;
        let mut spatial = data::renderer(context, &spatial_scene, &assets, config);
        let spatial_image = capture::draw(
            &mut spatial,
            context,
            &requests,
            &format!("e77-coat{coated}-{quality:?}-hism"),
        );
        capture::equal(&actual, &spatial_image);
        let (buffer, offset, bytes) = spatial
            .scene
            .visibility
            .as_ref()
            .unwrap()
            .test_spatial_stats(0);
        let stats = super::super::super::visibility::read_buffer(
            context.device(),
            context.queue(),
            buffer,
            offset,
            bytes,
        );
        assert!(stats.iter().any(|&word| word > 0));
        let mut changed = scene.clone();
        changed.objects[0]
            .material
            .inline_textures
            .specular
            .as_mut()
            .unwrap()
            .coordinates
            .factor
            .as_mut()
            .unwrap()
            .offset[0] += 0.4;
        direct.set_scene(&changed);
        let uv = capture::draw(
            &mut direct,
            context,
            &requests,
            &format!("e77-coat{coated}-{quality:?}-uv-change"),
        );
        assert_ne!(actual.hdr, uv.hdr);
        assert_eq!(actual.normal, uv.normal);
    }
    super::views::mixed(context, payload);
    super::views::multiview(context, payload);
    super::views::lod(context, payload);
}

fn local_config(
    quality: SpecularAaMode,
    visible: bool,
    samples: SceneMsaaMode,
) -> ProductionRendererConfig {
    let mut config = data::config(quality, visible, samples);
    config.gpu_local_lights = true;
    config
}
