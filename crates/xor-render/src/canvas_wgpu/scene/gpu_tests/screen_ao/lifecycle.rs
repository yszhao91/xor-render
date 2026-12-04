//! 原target账本/上传恢复和同票据lighting BG；不将池缓存当退款。
use super::fixture::*;
use crate::canvas_wgpu::CanvasRenderError;
use crate::{
    canvas_wgpu::scene::targets::AttachmentRole,
    production::{SceneMsaaMode, ScreenAoMode},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
pub(super) fn run(context: &Arc<GpuContext>) {
    let (scene, assets) = scene(false);
    let config = config(SceneMsaaMode::Disabled, ScreenAoMode::Ssao, u64::MAX);
    let mut actual = renderer(context, &scene, &assets, config);
    let a = [128, 64];
    let b = [160, 80];
    let ra = requests(&scene, a);
    let rb = requests(&scene, b);
    encode(&mut actual, context, a, &ra)
        .unwrap()
        .submit(context);
    settle(&mut actual, context);
    let budget = actual.scene.target_budget.clone();
    let first_used = budget.used_bytes();
    let held = actual.scene.screen_ao_lighting_snapshot().unwrap();
    let original = actual
        .scene
        .targets
        .as_ref()
        .unwrap()
        .screen_ao_allocation(AttachmentRole::ScreenAoFiltered)
        .unwrap()
        .lease()
        .clone();
    encode(&mut actual, context, b, &rb)
        .unwrap()
        .submit(context);
    settle(&mut actual, context);
    assert!(!held.same_resources(&actual.scene.screen_ao_lighting_snapshot().unwrap()));
    assert_eq!(original.bytes(), u64::from(a[0]) * u64::from(a[1]));
    let before = budget.used_bytes();
    let pool = actual.scene.target_pool.snapshot();
    let empty = encode(&mut actual, context, a, &[]).unwrap();
    assert_eq!(actual.upload_pool.test_last_read_resource_count(), 0);
    assert_eq!(budget.used_bytes(), before);
    assert_eq!(
        actual.scene.target_pool.snapshot().created_textures,
        pool.created_textures
    );
    drop(empty);
    // 真正未提交命令Drop，原ordinary上传/authoritative状态必须恢复后新编码一致。
    let canceled = encode(&mut actual, context, a, &ra).unwrap();
    drop(canceled);
    let recovered = encode(&mut actual, context, a, &ra)
        .unwrap()
        .submit(context);
    settle(&mut actual, context);
    let mut fresh = renderer(context, &scene, &assets, config);
    let expected = encode(&mut fresh, context, a, &ra).unwrap().submit(context);
    settle(&mut fresh, context);
    assert_eq!(
        recovered.hdr, expected.hdr,
        "取消后全HDR必须等于真实fresh SSAO"
    );
    assert_eq!(recovered.output, expected.output);
    let limit = first_used;
    let mut limited = renderer(
        context,
        &scene,
        &assets,
        super::fixture::config(SceneMsaaMode::Disabled, ScreenAoMode::Ssao, limit),
    );
    encode(&mut limited, context, a, &ra)
        .unwrap()
        .submit(context);
    settle(&mut limited, context);
    let old = limited.scene.screen_ao_lighting_snapshot().unwrap();
    let charged = limited.scene.target_budget.used_bytes();
    assert!(
        matches!(
            encode(&mut limited, context, b, &rb),
            Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
        ),
        "旧owner峰值不能提高原额度"
    );
    assert!(old.same_resources(&limited.scene.screen_ao_lighting_snapshot().unwrap()));
    assert_eq!(limited.scene.target_budget.used_bytes(), charged);
    let still = encode(&mut limited, context, a, &ra)
        .unwrap()
        .submit(context);
    settle(&mut limited, context);
    assert_eq!(still.hdr, expected.hdr);
    super::super::image::save("e81-ao-lifecycle","json",&serde_json::to_vec_pretty(&serde_json::json!({
        "same_hdr_after_cancel":true,"no_render_reads":0,"old_lighting_lease_bytes":original.bytes(),
        "first_target_live_bytes":first_used,"resized_target_live_bytes":before,
        "performance":"UNMEASURED","quality_scope":"bounded spatial functionality; not professional acceptance",
    })).unwrap());
    drop(original);
    drop(actual);
    assert_eq!(
        budget.used_bytes(),
        u64::from(a[0]) * u64::from(a[1]),
        "唯一旧filtered BG读者保留对应费用"
    );
    drop(held);
    assert_eq!(budget.used_bytes(), 0, "最后配对读者释放后退款");
}
