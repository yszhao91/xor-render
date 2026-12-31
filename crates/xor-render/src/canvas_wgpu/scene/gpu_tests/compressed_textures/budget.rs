//! 真低额度拒绝COW峰值；复用获准旧政策重试，原账本不因失败或观察者提前退款。
use super::{fixture as f, *};
pub(super) fn verify(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    // 两个物理分配，四级 RGBA 各 340 B，三级 BC7 各 48 B。
    // 只容纳新完整链，持有旧尾链时距同时驻留还差 1 B。
    const NEW: u64 = 2 * 340;
    const HELD: u64 = 268 + 2 * 48;
    const LIMIT: u64 = HELD + NEW - 1;
    let config = ProductionRendererConfig {
        resident_texture_budget_bytes: LIMIT,
        ..f::config(MaterialTextureEncodingPolicy::RequireBc7)
    };
    let mut renderer = f::renderer(context, scene, assets, config);
    let baseline = f::draw(&mut renderer, context);
    let old = owners::Owners::new(&renderer, assets);
    let accounts = lifetime::Ledgers::new(&renderer);
    let ledger = renderer.scene.resident_texture_budget.clone();
    let before = ledger.used_bytes();
    assert_eq!(before, HELD);
    renderer.set_material_texture_encoding(MaterialTextureEncodingPolicy::Rgba8);
    renderer
        .set_material_texture_residency(MaterialTextureResidencyPolicy::Full)
        .unwrap();
    assert!(matches!(
        f::encode(&mut renderer, context, true),
        Err(
            crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "常驻材质纹理",
                requested_bytes: NEW,
                reserved_bytes: HELD,
                max_bytes: LIMIT
            }
        )
    ));
    let after = ledger.used_bytes();
    assert_eq!(before, after);
    old.textures_same(&renderer, assets);
    assert_eq!(
        renderer.material_texture_encoding_status().accepted,
        MaterialTextureEncodingPolicy::RequireBc7
    );
    assert!(renderer.material_texture_encoding_status().pending);
    renderer.set_material_texture_encoding(MaterialTextureEncodingPolicy::RequireBc7);
    renderer
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(4))
        .unwrap();
    let retried = f::draw(&mut renderer, context);
    f::equal("e54-budget-retry", &retried, &baseline);
    old.geometry_same(&renderer, assets);
    old.textures_same(&renderer, assets);
    assert!(!renderer.material_texture_encoding_status().pending);
    let current = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .resident_stats()
        .current_capacity_bytes;
    let before_drop = ledger.used_bytes();
    drop((old, renderer));
    super::super::target_budget::support::wait(context.device());
    accounts.zero();
    accounts.save("e54-budget-final-ledgers");
    f::json(
        "e54-budget-ledger",
        serde_json::json!({"actual_limit":ledger.limit_bytes(),"actual_before":before,
        "actual_after_reject":after,"actual_before_drop":before_drop,"actual_final":ledger.used_bytes(),
        "actual_current_capacity":current,"requested_new_author_rgba_bytes":NEW,
        "individual_rgba_full_with_bank":268 + NEW,"peak_with_old_tail":HELD + NEW}),
    );
}
