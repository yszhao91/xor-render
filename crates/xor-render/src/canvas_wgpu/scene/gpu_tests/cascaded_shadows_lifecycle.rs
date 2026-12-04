//! CSM整批生命周期合同；只验证新增资源，不重跑旧GPU套件。
use super::{
    cascaded_shadows::{fixture as f, observation},
    *,
};
use crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey;
use std::sync::Arc;
use xor_gpu::GpuContext;
mod support;
use support::*;

#[test]
#[ignore = "真实GPU：CSM联合预算/COW旧BG和host/NoRender/真实取消恢复与最后退款"]
fn csm_joint_budgets_cow_no_render_and_cancel_preserve_actual_owners() {
    let ctx = f::context(false);
    let (source, assets) = f::scene();
    let views = f::requests(&source);
    let mut config = f::config(crate::production::DirectionalShadowMode::Cascades4, true);
    config.geometry_page_bytes = 1 << 20;
    let mut actual = f::renderer(&ctx, &source, &assets, config);
    f::draw(&mut actual, &ctx, &views);
    settle(&mut actual, &ctx);
    let initial = actual.diagnostics().frame_target_memory;
    let visibility = actual.scene.visibility_memory();
    assert_eq!(initial.shadow_csm_family_count, 2);
    assert_eq!(initial.shadow_csm_cascade_count, 4);
    assert_eq!(initial.shadow_capacity_bytes, 2 * 4 * 1024 * 1024 * 4);
    assert_eq!(initial.live_capacity_bytes, initial.current_capacity_bytes);
    reject(
        &ctx,
        &source,
        &assets,
        &views,
        config,
        initial.current_capacity_bytes - 1,
        true,
    );
    reject(
        &ctx,
        &source,
        &assets,
        &views,
        config,
        visibility.current_capacity_bytes - 1,
        false,
    );

    f::draw(&mut actual, &ctx, &views[..1]);
    settle(&mut actual, &ctx);
    let target_budget = actual.scene.target_budget.clone();
    let visibility_budget = actual.scene.visibility_budget.clone();
    let old_uniform = actual
        .scene
        .shadow_families
        .csm_uniform_ref(0)
        .unwrap()
        .snapshot();
    let old_array = array_owner(&actual);
    let old_bg = actual.scene.test_lighting_binding_resources();
    let held = f::encode(&mut actual, &ctx, &views[..1]).unwrap();
    let command = held.encoder.finish();
    let mut replaced = views.clone();
    replaced[0].id = "csm-replacement-0".into();
    let changed = f::draw(&mut actual, &ctx, &replaced);
    let new_uniform = actual
        .scene
        .shadow_families
        .csm_uniform_ref(0)
        .unwrap()
        .snapshot();
    assert!(
        !old_uniform.same_resources(&new_uniform),
        "F1→F2参数slab必须COW"
    );
    assert_ne!(
        old_array.0,
        array_owner(&actual).0,
        "完整view身份变化须替换实际array"
    );
    assert!(
        actual
            .diagnostics()
            .frame_target_memory
            .retained_capacity_bytes
            >= old_array.1.bytes() + old_uniform.lease().bytes()
    );
    fresh(
        &ctx,
        &source,
        &assets,
        &replaced,
        config,
        &actual,
        &changed,
        "e58-life-cow",
    );
    drop((
        old_array,
        old_uniform,
        old_bg,
        command,
        held.output,
        held.hdr,
        new_uniform,
    ));
    settle(&mut actual, &ctx);

    let old_casters = casters(&actual);
    let mut sphere = source.clone();
    for object in &mut sphere.objects {
        if object.shape == CanvasSceneShape::Cube {
            object.shape = CanvasSceneShape::Sphere;
        }
    }
    let rendered_index = actual.diagnostics().frame_index;
    let counts = (
        actual.scene.mesh.instances.len(),
        actual.scene.mesh.base_bins.len(),
    );
    actual.set_scene(&sphere);
    let empty =
        super::scene_msaa::fixture::encode(&mut actual, &ctx, f::EXTENT, &[], 1, true, false)
            .unwrap();
    assert_eq!(actual.upload_pool.test_last_read_resource_count(), 0);
    empty.submit(&ctx);
    settle(&mut actual, &ctx);
    assert_eq!(actual.diagnostics().frame_index, rendered_index);
    assert_eq!(
        counts,
        (
            actual.scene.mesh.instances.len(),
            actual.scene.mesh.base_bins.len()
        )
    );
    assert!(actual.scene.shadow_casters.is_none());
    let after_empty = f::draw(&mut actual, &ctx, &replaced);
    for ((_, old), (_, new)) in old_casters.iter().zip(casters(&actual)) {
        assert!(!old.same_allocation(&new));
    }
    fresh(
        &ctx,
        &sphere,
        &assets,
        &replaced,
        config,
        &actual,
        &after_empty,
        "e58-life-no-render",
    );
    drop(old_casters);
    settle(&mut actual, &ctx);

    actual.set_scene(&source);
    let canceled = f::encode(&mut actual, &ctx, &replaced).unwrap();
    let canceled_casters = casters(&actual);
    // 此区间不回读、不隐式提交；直接取消真正的生产命令后编码恢复帧。
    drop(canceled);
    let recovered = f::draw(&mut actual, &ctx, &replaced);
    let restored = casters(&actual);
    for ((old_buffer, old), (new_buffer, new)) in canceled_casters.iter().zip(&restored) {
        assert_ne!(old_buffer, new_buffer);
        assert!(!old.same_allocation(new));
    }
    fresh(
        &ctx,
        &source,
        &assets,
        &replaced,
        config,
        &actual,
        &recovered,
        "e58-life-cancel",
    );
    f::save("e58-life-recovered", &actual, &recovered);
    drop((canceled_casters, restored));
    settle(&mut actual, &ctx);
    let final_visibility = actual.scene.visibility_memory();
    assert_eq!(
        final_visibility.live_capacity_bytes,
        final_visibility.current_capacity_bytes
    );
    let target_current = actual.scene.targets.as_ref().unwrap().logical_bytes()
        + actual.scene.shadow_families.current_bytes()
        + actual.scene.shadow_families.uniform_capacity_bytes()
        + actual.scene.view_uniforms.capacity_bytes()
        + actual.scene.post.uniform_capacity_bytes();
    assert_eq!(target_budget.used_bytes(), target_current);
    let final_bg = actual.scene.test_lighting_binding_resources();
    let final_uniform = actual
        .scene
        .shadow_families
        .csm_uniform_ref(0)
        .unwrap()
        .snapshot();
    let final_command = f::encode(&mut actual, &ctx, &replaced).unwrap();
    let final_host = final_command.encoder.finish();
    drop(actual);
    assert!(target_budget.used_bytes() >= final_uniform.lease().bytes());
    drop((final_host, final_command.output, final_command.hdr));
    assert!(
        target_budget.used_bytes() > 0,
        "实际旧BG及参数Buffer仍拥有票据"
    );
    drop((final_bg, final_uniform));
    assert_eq!(target_budget.used_bytes(), 0);
    assert_eq!(visibility_budget.used_bytes(), 0);
    f::json(
        "e58-life-ledger",
        serde_json::json!({"initial_target":initial,"initial_visibility":visibility,"final_visibility":final_visibility,"current_target_capacity":target_current,"final_target_live":target_budget.used_bytes(),"final_visibility_live":visibility_budget.used_bytes(),"same_original_accounts":true,"performance":"UNMEASURED"}),
    );
}
