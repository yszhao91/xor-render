//! Full共享转Auto时保旧真实owner；候选独立发布，再Full/权威恢复不借失效资源。
use super::*;

#[test]
#[ignore = "实际GPU：Full共享→Auto保旧→候选发布→Full→权威恢复实际寿命/像素"]
fn physical_texture_sharing_transitions_auto_and_authoritative_rebuild() {
    let ctx = io::context(false);
    let (scene, mut assets) = input();
    let config = ProductionRendererConfig {
        resident_texture_budget_bytes: 4096,
        material_texture_streaming: MaterialTextureStreamingSettings {
            soft_budget_bytes: 2048,
            max_upload_bytes_per_frame: 512,
            texels_per_pixel: 1.,
            downshift_delay_frames: 2,
        },
        ..f::config()
    };
    let mut actual = f::renderer(&ctx, &scene, &assets, config);
    let before = f::draw(&mut actual, &ctx);
    f::settle(&mut actual, &ctx);
    shared(&actual, 84, 3);
    let old = owner(&actual, ALIAS);
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::Auto)
        .unwrap();
    let waiting = f::draw(&mut actual, &ctx);
    shared(&actual, 84, 3);
    assert_eq!(owner(&actual, ALIAS).0, old.0);
    io::equal("physical-sharing-auto-keeps-old", &waiting, &before);
    assets.textures[1] = alias_texture(8, [30, 220, 70, 255]);
    actual.set_assets(&assets);
    let ready = converge(&mut actual, &ctx);
    let changed = owner(&actual, ALIAS);
    let stable = owner(&actual, "revision-image");
    assert_ne!(changed.0, stable.0, "Auto独立候选不借固定质量共享策略");
    payload(&ctx, &changed.0, assets.textures[1].mips[0].rgba8.as_ref());
    payload(&ctx, &old.0, assets.textures[0].mips[0].rgba8.as_ref());
    f::reference(
        &actual,
        &ctx,
        &scene,
        &assets,
        &ready,
        "physical-sharing-auto-promoted",
    );
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::Full)
        .unwrap();
    let full = f::draw(&mut actual, &ctx);
    io::equal("physical-sharing-auto-back-full", &full, &ready);
    assert_eq!(
        actual
            .scene
            .materials
            .as_ref()
            .unwrap()
            .resident_stats()
            .resource_count,
        6
    );
    // Auto保留原owner合同；两来源改变后由固定质量新计划再建立一个真实根。
    assets.textures[0] = data::texture(2, [210, 30, 40, 255]);
    assets.textures[1] = alias_texture(9, [210, 30, 40, 255]);
    actual.set_assets(&assets);
    let shared_again = f::draw(&mut actual, &ctx);
    shared(&actual, 84, 3);
    io::equal("physical-sharing-full-restored", &shared_again, &before);
    f::settle(&mut actual, &ctx);
    drop((old, stable, changed));

    assets.textures[0] = data::texture(3, [180, 150, 35, 255]);
    assets.textures[1] = alias_texture(10, [180, 150, 35, 255]);
    actual.set_assets(&assets);
    let canceled = f::encode(&mut actual, &ctx, true).unwrap();
    let unsubmitted = owner(&actual, ALIAS);
    shared(&actual, 84, 3);
    drop(canceled);
    assert!(actual.material_texture_residency_status().pending);
    let recovered = f::draw(&mut actual, &ctx);
    assert!(
        actual.diagnostics().scene_mesh_rebuilt,
        "取消继续沿原权威恢复"
    );
    assert!(!actual.material_texture_residency_status().pending);
    shared(&actual, 84, 3);
    let replacement = owner(&actual, ALIAS);
    assert_ne!(
        replacement.0, unsubmitted.0,
        "权威恢复不能信旧编码时cache内容"
    );
    assert!(!replacement.1.same_allocation(&unsubmitted.1));
    payload(
        &ctx,
        &replacement.0,
        assets.textures[1].mips[0].rgba8.as_ref(),
    );
    f::reference(
        &actual,
        &ctx,
        &scene,
        &assets,
        &recovered,
        "physical-sharing-authoritative-fresh",
    );
    let budget = actual.scene.resident_texture_budget.clone();
    f::settle(&mut actual, &ctx);
    drop((replacement, unsubmitted, actual));
    super::super::super::target_budget::support::wait(ctx.device());
    assert_eq!(budget.used_bytes(), 0);
}

fn converge(actual: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) -> f::Capture {
    let mut steps = Vec::new();
    for step in 0..64 {
        let capture = f::draw(actual, ctx);
        let cache = actual.scene.materials.as_ref().unwrap();
        steps.push(
            serde_json::json!({"step": step,"streaming":actual.scene.texture_streaming_stats(),
            "current_capacity_bytes":cache.resident_stats().current_capacity_bytes}),
        );
        if cache.texture_graph_layout().len() == 2
            && cache.texture_graph_layout().iter().all(|entry| {
                entry.first_source_mip == 0
                    && entry.source_revision == if entry.key == ALIAS { 8 } else { 1 }
            })
            && !actual.material_texture_residency_status().pending
        {
            f::json("physical-sharing-auto-steps", serde_json::json!(steps));
            return capture;
        }
    }
    f::json("physical-sharing-auto-steps", serde_json::json!(steps));
    panic!("实际Auto候选在有界真实帧内未发布完整同版来源");
}
