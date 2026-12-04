//! CPU目录遮掉仍实际GPU持有的A时，异SHA同key/revision仍必须在安装前原子拒绝。
use super::*;
use crate::{canvas_wgpu::CanvasRenderError, production::RenderAssetSnapshot};
use xor_asset::{EnvironmentImportContext, EnvironmentImportSettings, EnvironmentImporter};

pub(super) fn reject_hidden_active_identity(
    renderer: &mut WgpuCanvasRenderer,
    a: &RenderEnvironmentAsset,
    scalar: &CanvasSceneEnvironment,
    label: &str,
) {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../xor-asset/tests/fixtures/environment/radiance-values.hdr");
    // 仅非法碰撞分支使用正式小文件；完整质量源仍固定1024，不降其Cook工作。
    let payload = EnvironmentImporter::load_payload(
        &path,
        &EnvironmentImportSettings::default(),
        &EnvironmentImportContext::default(),
    )
    .unwrap();
    let c =
        RenderEnvironmentAsset::from_payload(a.namespace(), a.key(), 2, payload.clone()).unwrap();
    let b = RenderEnvironmentAsset::from_payload(a.namespace(), a.key(), a.revision(), payload)
        .unwrap();
    assert_ne!(a.content_id(), b.content_id());
    let active = renderer.test_prepared_environment_outputs().unwrap();
    renderer.replace_assets(RenderAssetSnapshot {
        environments: vec![c.clone()],
        ..Default::default()
    });
    // 未render：CPU目录现在只有C；GPU仍实际A，不靠重新Cook造当前状态。
    let before = renderer.test_prepared_environment_input_snapshot();
    assert_eq!(before.0, vec![c]);
    let scene = renderer.scene_snapshot().clone();
    let memory = renderer.diagnostics().environment.memory;
    let result = renderer.install_prepared_environment(&b, scalar);
    assert!(matches!(
        result,
        Err(CanvasRenderError::EnvironmentIdentityCollision)
    ));
    let after = renderer.test_prepared_environment_input_snapshot();
    assert_eq!(before, after, "拒绝不许发布目录/revision/dirty");
    assert_eq!(renderer.scene_snapshot(), &scene);
    assert_eq!(renderer.diagnostics().environment.memory, memory);
    let still_active = renderer.test_prepared_environment_outputs().unwrap();
    assert_eq!(
        (&active.diffuse, &active.prefilter, &active.dfg),
        (
            &still_active.diffuse,
            &still_active.prefilter,
            &still_active.dfg
        )
    );
    support::report(
        &format!("{label}-hidden-active-collision"),
        serde_json::json!({
            "active_revision":a.revision(),"active_sha":a.content_id(),"rejected_sha":b.content_id(),
            "cpu_catalog_and_revision_dirty_unchanged":true,"actual_gpu_handles_unchanged":true,
            "no_gpu_command_encoded_by_rejected_install":true,"memory":memory,
        }),
    );
    drop(before);
    drop(after);
    drop(active);
    drop(still_active);
    renderer.replace_assets(RenderAssetSnapshot {
        environments: vec![a.clone()],
        ..Default::default()
    });
}
