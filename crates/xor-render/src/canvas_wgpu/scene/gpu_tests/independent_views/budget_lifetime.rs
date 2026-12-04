//! 整个target账本的早失败、真实旧命令和owner、删view退款与取消恢复。
use super::{fixture as f, *};
use crate::{canvas_wgpu::CanvasRenderError, production::SpatialAaMode};

fn ids(renderer: &WgpuCanvasRenderer) -> Vec<u64> {
    renderer
        .scene
        .shadow_families
        .resource_layouts()
        .iter()
        .map(|layout| layout.lease.id())
        .collect()
}
fn uniform_bytes(context: &Arc<GpuContext>) -> u64 {
    let limits = context.device().limits();
    super::super::super::view_uniforms::ViewUniformLayout::plan(&limits)
        .unwrap()
        .bytes()
        + super::super::super::PostProcessor::uniform_capacity(&limits).unwrap()
}

#[test]
#[ignore = "真实GPU：独立阴影全活预算、固定Uniform早拒绝、取消恢复及强owner最终退款"]
fn independent_views_joint_target_budget_and_real_owners_survive_cancel_and_release() {
    let ctx = f::context(false);
    let seed_bytes = uniform_bytes(&ctx);
    let low = ProductionRendererConfig {
        target_budget_bytes: seed_bytes - 1,
        ..f::config(false, false, SpatialAaMode::Disabled)
    };
    assert!(matches!(
        WgpuCanvasRenderer::try_with_context(&ctx, FORMAT, 1, low),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert!(matches!(
        WgpuCanvasRenderer::try_with_config(ctx.device(), FORMAT, 1, low),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));

    let (scene, assets) = f::data();
    let requests = f::views();
    let shadow_bytes = 4 * 1024 * 1024_u64;
    let main_bytes = 12 * u64::from(f::EXTENT[0]) * u64::from(f::EXTENT[1]) + 8;
    let quota = seed_bytes + main_bytes + 4 * shadow_bytes;
    let config = ProductionRendererConfig {
        target_budget_bytes: quota,
        shadow_quality: ShadowQuality::Low,
        ..f::config(false, false, SpatialAaMode::Disabled)
    };
    let mut renderer = f::renderer(&ctx, &scene, &assets, config);
    assert_eq!(renderer.scene.target_budget.used_bytes(), seed_bytes);
    let capture = f::draw(&mut renderer, &ctx, &requests);
    f::save("e50-budget-four", &renderer, &capture);
    let before = ids(&renderer);
    assert_eq!(renderer.scene.target_budget.used_bytes(), quota);
    assert_eq!(
        renderer
            .diagnostics()
            .frame_target_memory
            .current_capacity_bytes,
        quota
    );
    let held = f::encode(&mut renderer, &ctx, &requests)
        .unwrap()
        .encoder
        .finish();

    let mut replaced = requests.clone();
    replaced[3].id = "replacement-view".into();
    assert!(matches!(
        f::encode(&mut renderer, &ctx, &replaced),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(ids(&renderer), before, "纯计划拒绝不能创建或交换族");
    assert_eq!(renderer.scene.target_budget.used_bytes(), quota);
    for bad in [
        {
            let mut v = requests.clone();
            v[1].id = v[0].id.clone();
            v
        },
        {
            let mut v = requests.clone();
            v[1].rect = v[0].rect;
            v
        },
        {
            let mut v = requests.clone();
            v[0].view_camera.as_mut().unwrap().camera.position[0] = f32::NAN;
            v
        },
    ] {
        assert!(matches!(
            f::encode(&mut renderer, &ctx, &bad),
            Err(CanvasRenderError::InvalidCanvasView { .. })
        ));
        assert_eq!(ids(&renderer), before);
        assert_eq!(renderer.scene.target_budget.used_bytes(), quota);
    }

    f::draw(&mut renderer, &ctx, &requests[..1]);
    assert_eq!(renderer.scene.shadow_families.resource_count(), 1);
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        quota,
        "旧host命令仍拥有删除的三族"
    );
    assert!(matches!(
        f::encode(&mut renderer, &ctx, &replaced),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    drop(held);
    // 保留真实NoRender恢复命令；它只重放Copy，不能继承原帧的阴影/主附件Read票据。
    let empty = super::super::scene_msaa::fixture::encode(
        &mut renderer,
        &ctx,
        f::EXTENT,
        &[],
        1,
        true,
        false,
    )
    .unwrap()
    .encoder
    .finish();
    let recovered = f::draw(&mut renderer, &ctx, &replaced);
    f::save("e50-budget-after-cancel", &renderer, &recovered);
    assert_eq!(capture.output, recovered.output);
    assert_eq!(capture.hdr, recovered.hdr);
    assert_eq!(renderer.scene.target_budget.used_bytes(), quota);
    assert_eq!(
        renderer
            .diagnostics()
            .frame_target_memory
            .shadow_family_count,
        4
    );

    let scene_group = renderer.scene.uniform_bind_group.clone();
    let post_owner = renderer.scene.post.test_uniform_owner();
    let lighting_owner = renderer.scene.test_lighting_binding_resources();
    let budget = renderer.scene.target_budget.clone();
    let final_host = f::encode(&mut renderer, &ctx, &replaced)
        .unwrap()
        .encoder
        .finish();
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        quota,
        "renderer析构不能提前给实际旧host退款"
    );
    drop(final_host);
    assert_eq!(budget.used_bytes(), seed_bytes + shadow_bytes);
    drop(lighting_owner);
    assert_eq!(
        budget.used_bytes(),
        seed_bytes,
        "真实NoRender命令没有原Shadow读者收费"
    );
    drop(scene_group);
    drop(post_owner);
    drop(empty);
    assert_eq!(
        budget.used_bytes(),
        0,
        "最后实际command/BG/Buffer配对owner释放才退款"
    );
    super::super::image::save(
        "e50-budget-owner-release",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "uniform_seed_bytes":seed_bytes, "main_bytes":main_bytes,
            "shadow_bytes_per_family":shadow_bytes, "family_count":4, "quota":quota,
            "same_original_ledger":true, "final_charge":budget.used_bytes(),
            "performance":"UNMEASURED", "native_product":"UNVERIFIED",
        }))
        .unwrap(),
    );
}
