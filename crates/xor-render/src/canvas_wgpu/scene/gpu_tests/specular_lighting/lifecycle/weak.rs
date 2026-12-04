//! 低设备精确拒绝保原实际Owner；先保存真实Err，不把未知失败当容量覆盖。
use super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests::specular_lighting) fn check(
    context: &Arc<GpuContext>,
    payload: &xor_asset::TexturePayload,
) {
    let (scene, assets) = data::data(payload);
    let mut renderer = data::renderer(
        context,
        &scene,
        &assets,
        data::config(
            SpecularAaMode::GeometricAndTexture,
            false,
            SceneMsaaMode::Disabled,
        ),
    );
    context
        .submit_frame(capture::commands(&mut renderer, context, &[]).unwrap())
        .unwrap();
    wait(context);
    let ledger = renderer.scene.instance_buffers.resource_budget().clone();
    let target = renderer.scene.target_budget.clone();
    let fees = (ledger.used_bytes(), target.used_bytes());
    let old = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_specular_owners();
    let mut request = data::request();
    request.auxiliary_outputs = CanvasAuxiliaryOutputs::NONE;
    let rejected = capture::commands(&mut renderer, context, &[request]);
    let failure = rejected.as_ref().err().map(|error| format!("{error:?}"));
    crate::canvas_wgpu::scene::gpu_tests::image::save(
        "e77-weak-sampling-rejection", "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "error":failure,"expected_required":19,"actual_available":context.device().limits().max_sampled_textures_per_shader_stage,
            "environment_flavor":format!("{:?}",renderer.scene.pipelines.environment_flavor),
            "material_quality":format!("{:?}",renderer.scene.pipelines.material_quality),
            "before_fees":[fees.0,fees.1],"after_attempt_fees":[ledger.used_bytes(),target.used_bytes()]
        })).unwrap(),
    );
    assert!(
        matches!(
            rejected,
            Err(CanvasRenderError::UnsupportedMaterialSampling {
                limit: "max_sampled_textures_per_shader_stage",
                required: 19,
                available: 16
            })
        ),
        "完整coat双Stats+HDR+spec加原fine-normal=19，真实拒绝应为19/16，错误：{failure:?}"
    );
    assert_eq!((ledger.used_bytes(), target.used_bytes()), fees);
    assert_eq!(renderer.scene.pipelines.specular_pipeline_count(), 0);
    assert_eq!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_specular_owners()[0]
            .1
            .allocation_identity(),
        old[0].1.allocation_identity()
    );
    drop(old);
    drop(renderer);
    wait(context);
    assert_eq!(ledger.used_bytes(), 0);
    assert_eq!(target.used_bytes(), 0);
}
