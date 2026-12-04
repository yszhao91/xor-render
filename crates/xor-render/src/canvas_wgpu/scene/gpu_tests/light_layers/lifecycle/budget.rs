//! 同原ledger的准入拒绝保持实际owners/Uniform/identity，不临时加额度。
use super::super::{fixture as f, *};
use crate::canvas_wgpu::CanvasRenderError;
pub(super) fn verify(context: &Arc<GpuContext>) {
    let (mut scene, assets) = f::data();
    let before = scene.clone();
    let config = ProductionRendererConfig {
        gpu_local_lights: true,
        local_lighting_budget_bytes: 320,
        ..f::config()
    };
    let mut actual = f::renderer(context, &scene, &assets, config);
    let initial = f::draw(&mut actual, context);
    let table = &actual.scene.local_lighting.table;
    let owner = (table.buffer.clone(), table.lease.clone());
    let rows = f::words(context, &owner.0, "e51-budget-rows-before");
    let ledger = actual.scene.local_lighting.budget.clone();
    let used = ledger.used_bytes();
    let tables = actual.scene.instance_buffers.storage_buffers().unwrap();
    let leases = actual.scene.instance_buffers.storage_leases().unwrap();
    let metadata = (tables[3].clone(), leases[3].clone());
    let before_meta = f::words(context, &metadata.0, "e51-budget-meta-before");
    let mut lamp = scene.lights[1].clone();
    lamp.id = "over-quota-fifth".into();
    lamp.illumination_mask = CanvasLayerMask::from_bits(1 << 31);
    scene.lights.push(lamp);
    actual.set_scene(&scene);
    assert!(
        matches!(
            f::encode(&mut actual, context),
            Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
        ),
        "整批灯/Catalog新分配先拒绝"
    );
    let after_reject = ledger.used_bytes();
    assert_eq!(after_reject, used);
    assert_eq!(owner.0, actual.scene.local_lighting.table.buffer);
    assert!(owner
        .1
        .same_allocation(&actual.scene.local_lighting.table.lease));
    assert_eq!(
        &metadata.0,
        actual.scene.instance_buffers.storage_buffers().unwrap()[3]
    );
    assert_eq!(f::words(context, &owner.0, "e51-budget-rows-after"), rows);
    assert_eq!(
        f::words(context, &metadata.0, "e51-budget-meta-after"),
        before_meta
    );
    super::super::uniform_probe::verify(&actual, context, &before, "e51-budget-uniform-unchanged");
    actual.set_scene(&before);
    let recovered = f::draw(&mut actual, context);
    f::equal("e51-budget-retry", &recovered, &initial);
    let before_drop = ledger.used_bytes();
    let table_capacity = actual.scene.local_lighting.table.capacity;
    let scene_slab = actual.scene.view_uniforms.capacity_bytes();
    drop(metadata);
    drop(owner);
    drop(actual);
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    let final_used = ledger.used_bytes();
    super::super::super::image::save("e51-budget-ledger", "json", &serde_json::to_vec_pretty(&serde_json::json!({"actual_limit_bytes":ledger.limit_bytes(), "actual_used_before":used, "actual_used_after_reject":after_reject, "actual_used_before_drop":before_drop, "actual_final_used":final_used, "actual_light_table_capacity_bytes":table_capacity, "actual_scene_uniform_slab_bytes":scene_slab})).unwrap());
    assert_eq!(final_used, 0, "最后真实owner与host结束才退款");
}
