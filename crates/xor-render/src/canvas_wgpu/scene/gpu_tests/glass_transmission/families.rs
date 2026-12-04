//! 四真实材质族与双统计/HDR消费；低device明确拒绝，不删统计降质。
use super::*;
pub(super) fn check(context: &Arc<GpuContext>) {
    let payload = super::super::normal_moments::producer::cook(true);
    let normal = super::super::normal_moments::producer::texture(&payload);
    let pair = crate::production::RenderNormalMomentAsset {
        texture_key: normal.key.clone(),
        texture_revision: normal.revision,
        chain: payload.normal_statistics.as_ref().unwrap().clone(),
    };
    for family in 0..4 {
        let (mut scene, mut assets) = fixture::data();
        assets.textures.push(normal.clone());
        assets.normal_statistics.push(pair.clone());
        assets
            .textures
            .push(fixture::texture("e78-linear", [255; 4]));
        let material = &mut scene.objects[0].material;
        material.inline_surface.ior = Some(1.5);
        material.inline_textures.normal = Some(normal.key.clone());
        material.inline_textures.transmission = Some(xor_asset::MaterialTransmissionTextures {
            factor: Some("e78-linear".into()),
            ..Default::default()
        });
        material.inline_textures.volume = Some(xor_asset::MaterialVolumeTextures {
            thickness: Some("e78-linear".into()),
            ..Default::default()
        });
        if family & 1 != 0 {
            material.inline_surface.clearcoat = Some(xor_asset::ClearcoatParameters {
                factor: 0.6,
                roughness: 0.15,
                normal_scale: -1.2,
            });
            material.inline_textures.clearcoat = Some(xor_asset::MaterialClearcoatTextures {
                factor: Some("e78-linear".into()),
                roughness: Some("e78-linear".into()),
                normal: Some(normal.key.clone()),
                ..Default::default()
            });
        }
        if family & 2 != 0 {
            material.inline_surface.specular = Some(xor_asset::SpecularParameters {
                factor: 0.75,
                color: [1., 0.5, 0.25],
            });
            let mut color = fixture::texture("e78-srgb", [255, 220, 180, 255]);
            color.srgb = true;
            assets.textures.push(color);
            material.inline_textures.specular = Some(xor_asset::MaterialSpecularTextures {
                factor: Some("e78-linear".into()),
                color: Some("e78-srgb".into()),
                ..Default::default()
            });
        }
        let mut config =
            fixture::config(SceneMsaaMode::Disabled, SpecularAaMode::GeometricAndTexture);
        config.gpu_environment_ibl = true;
        config.gpu_visibility = true;
        config.gpu_multi_draw = true;
        let mut r = fixture::renderer(context, &scene, &assets, config);
        let request = fixture::request();
        let value = capture::draw(
            &mut r,
            context,
            std::slice::from_ref(&request),
            &format!("e78-family-{family}-dual-statistics"),
        );
        assert!(capture::center(&value.hdr)[0] > 0.);
        assert_eq!(r.scene.mesh.glass.len(), 1);
        assert_eq!(
            r.scene.pipelines.glass_pipeline_count(),
            4,
            "只有实际full族"
        );
        match context.indexed_indirect_count_support().reason() {
            xor_gpu::IndexedIndirectCountReason::Supported => {
                assert!(r.diagnostics().capabilities.gpu_multi_draw_count);
                assert!(
                    r.diagnostics().work.multi_draw_indexed_indirect_count_calls > 0,
                    "已获准的两个原bin必须真实Count消费"
                );
            }
            xor_gpu::IndexedIndirectCountReason::Dx12FirstInstanceUnavailable => {
                assert_eq!(context.adapter().get_info().backend, wgpu::Backend::Dx12);
                assert!(!r.diagnostics().capabilities.gpu_multi_draw_count);
                assert!(r.diagnostics().work.multi_draw_indexed_indirect_calls > 0);
                assert_eq!(
                    r.diagnostics().work.multi_draw_indexed_indirect_count_calls,
                    0
                );
            }
            reason => panic!("本专项出现未经预计的Count准入原因：{reason:?}"),
        }
        if family == 3 {
            let weak = super::super::shared_surface::fixture::context_with_sampled_limit(false, 22);
            let mut weak_r = fixture::renderer(&weak, &scene, &assets, config);
            // 前序Main需要19；22恰低于Glass23，隔离真正Glass门，不能把旧18/19当Glass拒绝。
            let limits = weak.device().limits();
            let rejected = capture::encode(&mut weak_r, &weak, std::slice::from_ref(&request));
            let failure = rejected.as_ref().err().map(|error| format!("{error:?}"));
            let other_gates = limits.max_samplers_per_shader_stage >= 15
                && limits.max_uniform_buffers_per_shader_stage >= 9
                && limits.max_bindings_per_bind_group >= 52
                && limits.max_bind_groups >= 4
                && limits.max_dynamic_uniform_buffers_per_pipeline_layout >= 3
                && limits.max_uniform_buffer_binding_size
                    >= crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE;
            super::super::image::save("e78-weak-sampling-rejection", "json",
                &serde_json::to_vec_pretty(&serde_json::json!({
                    "error":failure,"expected_texture_requirement":23,"actual_sampled_available":limits.max_sampled_textures_per_shader_stage,
                    "main_owner_required":19,"main_owner_qualified":limits.max_sampled_textures_per_shader_stage>=19,
                    "required_samplers":15,"required_uniforms":9,"required_dynamic_uniforms":3,"required_bindings":52,
                    "other_glass_limit_gates_satisfied":other_gates,"actual_device_limits":format!("{limits:?}"),
                    "environment_flavor":format!("{:?}",weak_r.scene.pipelines.environment_flavor),
                    "material_quality":format!("{:?}",weak_r.scene.pipelines.material_quality),
                    "storage_instances":weak_r.scene.pipelines.storage_instances,"shadow_cascades":weak_r.scene.pipelines.shadow_cascades,
                    "coated":true,"specular_textured":true
                })).unwrap());
            assert!(
                other_gates
                    && weak_r.scene.pipelines.storage_instances
                    && !weak_r.scene.pipelines.shadow_cascades
            );
            assert_eq!(
                weak_r.scene.pipelines.environment_flavor,
                crate::canvas_wgpu::scene::environment::EnvironmentPipelineFlavor::FullBindings
            );
            assert_eq!(
                weak_r.scene.pipelines.material_quality,
                SpecularAaMode::GeometricAndTexture
            );
            assert_eq!(limits.max_sampled_textures_per_shader_stage, 22);
            assert!(
                matches!(
                    rejected,
                    Err(CanvasRenderError::InvalidSceneInstance {ref object_id,reason})
                        if object_id.as_str()=="__xor_glass_capabilities" && reason=="实际玻璃/清漆/高光/统计组合超过获准的贴图、采样器、Uniform或动态绑定限额"
                ),
                "必须是原Glass限额Owner精确拒绝，不能接受未知失败：{failure:?}"
            );
            assert_eq!(weak_r.scene.pipelines.glass_pipeline_count(), 0);
            assert!(weak_r.scene.test_glass_owners().is_none());
            super::lighting::check(context, &scene, &assets, config, &value);
        }
    }
}
