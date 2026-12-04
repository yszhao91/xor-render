//! 原域额度不足在Scope前整批拒绝Count七Buffer，不释放旧owner骗过峰值。
use super::{fixture as f, lifecycle_support as s, observation as o, *};

pub(super) fn verify(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    warm: &WgpuCanvasRenderer,
    label: &str,
) {
    let Some(count) = o::count(warm) else {
        f::json(
            label,
            serde_json::json!({"actual_backend":format!("{:?}",context.adapter().get_info().backend),
            "count_admission":"NOT_APPLICABLE: actual core29 DX12 fallback","count_allocations":0}),
        );
        return;
    };
    let count_bytes = count.buffer_sizes().iter().sum::<u64>();
    assert_eq!(count_bytes, count.memory().current_capacity_bytes);
    let required = s::producer_budget(warm).used_bytes();
    let mut config = f::config(warm.scene.lod_enabled, false);
    if warm.scene.lod_enabled {
        config.mesh_lod_budget_bytes = required - 1;
    } else {
        config.visibility_budget_bytes = required - 1;
    }
    let mut constrained = f::renderer(context, scene, assets, config, false);
    let accounts = s::Ledgers::new(&constrained);
    let budget = s::producer_budget(&constrained);
    let before = budget.used_bytes();
    let err = match f::encode(&mut constrained, context, &data::views(scene, [3, 3])) {
        Ok(_) => panic!("比实际全部当前费用少1必须拒绝，而非省掉Count或抬额度"),
        Err(error) => error,
    };
    assert!(
        matches!(&err,crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded {requested_bytes,..} if *requested_bytes==count_bytes),
        "必须拒绝Count的七Buffer整批费用，原producer本身在此额度可准入: {err}"
    );
    assert_eq!(budget.used_bytes(), before);
    assert!(constrained.scene_dirty);
    assert!(o::count(&constrained).is_none());
    f::json(
        label,
        serde_json::json!({"actual_limit":budget.limit_bytes(),"actual_used_before":before,
        "actual_used_after_reject":budget.used_bytes(),"warm_actual_used":required,
        "actual_count_seven_bytes":count_bytes,"actual_error":err.to_string(),
        "scope":"真实联合准入未创建/交换Count或producer；可重试权威scene"}),
    );
    // 新合法配置在同Context重试同scene；不公开改变已构造ledger上限。
    let mut retry = f::renderer(
        context,
        scene,
        assets,
        f::config(warm.scene.lod_enabled, false),
        false,
    );
    let actual = f::draw(&mut retry, context, &data::views(scene, [3, 3]));
    let mut fixed = f::renderer(
        context,
        scene,
        assets,
        f::config(warm.scene.lod_enabled, false),
        true,
    );
    let reference = f::draw(&mut fixed, context, &data::views(scene, [3, 3]));
    f::equal(&format!("{label}-retry"), &actual, &reference);
    drop((constrained, retry, fixed));
    super::super::target_budget::support::wait(context.device());
    accounts.zero();
    accounts.save(&format!("{label}-final"));
}
