//! 旧+新真实Texture版本共同收费；不足时原quota/旧GPU状态/待更新都保留。
use super::{fixture as f, owners::*, *};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn verify(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let fee = 268
        + assets.textures[0]
            .mips
            .iter()
            .map(|m| m.rgba8.len() as u64)
            .sum::<u64>();
    let config = ProductionRendererConfig {
        resident_texture_budget_bytes: fee,
        ..f::config()
    };
    let mut actual = f::renderer(ctx, scene, assets, config);
    let baseline = f::draw(&mut actual, ctx);
    f::settle(&mut actual, ctx);
    let accounts = Ledgers::new(&actual);
    let directories = Directories::new(&actual);
    let texture = TextureReaders::new(&actual);
    let quota = actual.scene.resident_texture_budget.clone();
    assert_eq!(quota.limit_bytes(), fee);
    assert_eq!(quota.used_bytes(), fee);
    let mut next = assets.clone();
    next.textures[0] = data::texture(assets.textures[0].revision + 1, [10, 230, 240, 255]);
    actual.set_assets(&next);
    let used = accounts.used();
    assert!(matches!(
        f::encode(&mut actual, ctx, true),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(
        accounts.used(),
        used,
        "纯准入拒绝不提交新GPU业务，所有临时reserve退款"
    );
    assert_eq!(quota.limit_bytes(), fee, "不隐式提高用户额度");
    assert!(!actual.assets_dirty && actual.texture_residency_dirty);
    directories.same(&actual, true);
    texture.same(&actual);
    fixture::json(
        "e70-budget-rejected",
        serde_json::json!({"actual_quota":quota.limit_bytes(),
        "actual_used":quota.used_bytes(),"actual_pending":actual.material_texture_residency_status().pending}),
    );
    actual.set_assets(assets);
    let retry = f::draw(&mut actual, ctx);
    io::equal("e70-budget-author-retry", &retry, &baseline);
    directories.same(&actual, true);
    drop((directories, texture, actual));
    super::super::target_budget::support::wait(ctx.device());
    accounts.zero();
}
