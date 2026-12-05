//! 单一综合合同：排队/Copy-only NoRender、旧命令、热COW、真正全取消及原预算。
use super::{fixture as f, *};
mod budget;
mod cancellation;
mod joint;

#[test]
#[ignore = "真实GPU：queued quality/实际COW旧BG+Pending/NoRender/全取消恢复/低budget退款"]
fn texture_residency_quality_versions_cancellation_and_budget_are_actual() {
    let context = f::context(false);
    let (mut scene, mut assets) = super::data::input(1);
    // 使自然LOD低于first，显式最大尺寸确实改变作者颜色，而非只换descriptor。
    assets.meshes[0].vertices = assets.meshes[0]
        .vertices
        .iter()
        .cloned()
        .map(|mut vertex| {
            vertex.uv = vertex.uv.map(|value| value / 12.0);
            vertex
        })
        .collect::<Vec<_>>()
        .into();
    let config = ProductionRendererConfig {
        gpu_visibility: true,
        gpu_mesh_lod: true,
        ..f::config(MaterialTextureResidencyPolicy::Full)
    };
    let mut actual = f::renderer(&context, &scene, &assets, config);
    let before = f::draw(&mut actual, &context);
    f::save("e52-life-full", &actual, &before);
    super::payload::verify(&actual, &context, &assets, [0; 5], "e52-life-full");
    let owners = super::owners::Owners::new(&actual, &assets);
    let texture_budget = actual.scene.resident_texture_budget.clone();
    let table_budget = actual.scene.instance_buffers.resource_budget().clone();
    let old_capacity = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .resident_stats()
        .current_capacity_bytes;
    let held = f::encode(&mut actual, &context, true).unwrap();
    let old_history = super::super::data_layers::fixture::words(
        &context,
        actual.scene.lod.as_ref().unwrap().test_history(),
        "e52-life-history-before-norender",
    );
    let old_sampling = super::sampling_probe::words(&actual, &context, "e52-life-old-sampling");
    assert!(actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(128))
        .unwrap());
    let queued = actual.material_texture_residency_status();
    assert!(queued.pending);
    assert_eq!(queued.accepted, MaterialTextureResidencyPolicy::Full);
    f::json(
        "e52-life-queued",
        serde_json::json!({"actual_status":queued,
        "actual_texture_used":texture_budget.used_bytes(),"actual_table_used":table_budget.used_bytes()}),
    );
    // 仅Copy的NoRender可接受版本，完成不等于已Raster/呈现。
    let copied = f::encode(&mut actual, &context, false).unwrap();
    assert_eq!(
        actual.material_texture_residency_status().accepted,
        MaterialTextureResidencyPolicy::MaxDimension(128)
    );
    copied.submit(&context);
    assert_eq!(
        super::super::data_layers::fixture::words(
            &context,
            actual.scene.lod.as_ref().unwrap().test_history(),
            "e52-life-history-after-norender"
        ),
        old_history,
        "NoRender没有Select；所有GPU历史字节原样"
    );
    assert_texture_only(&actual);
    let firsts = f::firsts(&assets, 128);
    owners.assert_geometry_same(&actual, &assets);
    for (old, asset) in owners.textures.iter().zip(&assets.textures) {
        let current = actual
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_asset_texture_with_resource(&asset.key);
        // AO作者63已符合128，其他槽真实COW；复用槽仍保原票据。
        if asset.mips[0].width.max(asset.mips[0].height) > 128 {
            assert_ne!(old.0, current.0);
            assert!(!old.1.same_allocation(&current.1));
        } else {
            assert_eq!(old.0, current.0);
            assert!(old.1.same_allocation(&current.1));
        }
    }
    let after_copy = texture_budget.used_bytes();
    assert!(after_copy > old_capacity, "旧Full owner和新tail同时收费");
    let changed = f::draw(&mut actual, &context);
    assert_ne!(before.hdr, changed.hdr, "驻留策略实际影响五槽采样");
    f::save("e52-life-tail", &actual, &changed);
    super::payload::verify(&actual, &context, &assets, firsts, "e52-life-tail");
    let current = super::owners::Owners::new(&actual, &assets);
    assert_ne!(
        owners.sampling[0].0, current.sampling[0].0,
        "NPOT/短轴梯度不同的新48B owner"
    );
    assert!(!owners.sampling[0].1.same_allocation(&current.sampling[0].1));
    assert_eq!(
        super::sampling_probe::words_with_group(
            &actual,
            &context,
            "e52-life-actual-old-bg48",
            Some(&owners.groups[0].0)
        ),
        old_sampling,
        "重绑不能改旧BG的实际48B内容"
    );
    owners.verify_original_bytes(&context, &assets);
    let old_output = held.submit(&context);
    f::equal("e52-life-old-command", &old_output, &before);
    let (mut reference, views) = f::reference(
        &context,
        &scene,
        &assets,
        config,
        firsts,
        &actual.scene.pipelines,
    );
    f::equal(
        "e52-life-tail-fullview",
        &changed,
        &f::draw(&mut reference, &context),
    );
    drop((reference, views));
    let stable_before = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_sampling_owners();
    assert!(actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(129))
        .unwrap());
    let stable = f::draw(&mut actual, &context);
    current.assert_geometry_same(&actual, &assets);
    current.assert_texture_same(&actual, &assets);
    assert_eq!(
        stable_before[0].0,
        actual
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_sampling_owners()[0]
            .0
    );
    assert_eq!(
        actual
            .diagnostics()
            .texture_residency
            .uploaded_sampling_uniform_bytes,
        0
    );
    f::equal("e52-life-same-first", &stable, &changed);
    f::json(
        "e52-life-cow",
        serde_json::json!({"actual_old_capacity":old_capacity,
        "actual_after_copy_used":after_copy,"actual_texture_used":texture_budget.used_bytes(),
        "actual_table_used":table_budget.used_bytes(),"actual_status":actual.material_texture_residency_status()}),
    );
    drop((owners, current, stable_before));
    joint::verify(&mut actual, &context, &mut scene, &assets, config);
    cancellation::verify(&mut actual, &context, &scene, &assets, config);
    drop(actual);
    super::super::target_budget::support::wait(context.device());
    assert_eq!(texture_budget.used_bytes(), 0);
    assert_eq!(table_budget.used_bytes(), 0);
    f::json(
        "e52-life-final-ledgers",
        serde_json::json!({"actual_texture_final":texture_budget.used_bytes(),
        "actual_table_final":table_budget.used_bytes()}),
    );
    budget::verify(&context, &scene, &assets);
}

fn assert_texture_only(actual: &WgpuCanvasRenderer) {
    let diagnostics = actual.diagnostics();
    assert!(
        !diagnostics.scene_mesh_rebuilt
            && !diagnostics.scene_bounds_rebuilt
            && !diagnostics.spatial.tree_rebuilt
    );
    assert_eq!(
        diagnostics.uploaded_vertex_bytes
            + diagnostics.uploaded_index_bytes
            + diagnostics.uploaded_instance_bytes
            + diagnostics.uploaded_bounds_bytes
            + diagnostics.uploaded_material_parameter_bytes,
        0,
        "纯纹理quality没有对象/几何/材质参数Copy"
    );
    assert_eq!(diagnostics.local_lighting.uploaded_light_bytes, 0);
}
