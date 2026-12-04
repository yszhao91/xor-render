//! 真编码/提交/取消与旧BG owner下的只读观察；不以UI JSON镜像充作GPU完成。
use super::{
    fixture as f,
    ledgers::{query, Ledgers},
};
use crate::production::{EncodedCapacityScope, ProductionPass};
#[test]
#[ignore = "真实设备TAA/账本/生命周期综合，由Root集中执行"]
fn resource_budget_query_is_read_only_and_separates_encode_submit_and_held_history() {
    let context = f::context();
    let mut renderer = f::renderer(&context);
    let ledgers = Ledgers::new(&renderer);
    let initial = query(&renderer, &ledgers, &context, "e71-resource-initial");
    assert_eq!(initial.last_encoded_frame_index, None);
    assert!(initial
        .budgets
        .iter()
        .all(|row| row.last_encoded_current_bytes.is_none()));
    let a = f::encode(&mut renderer, &context, true);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), None);
    let encoded = query(
        &renderer,
        &ledgers,
        &context,
        "e71-resource-encoded-not-submitted",
    );
    assert_eq!(encoded.last_encoded_frame_index, Some(1));
    assert!(encoded.uploads.encoded_or_submitted_unfinished > 0);
    assert!(encoded
        .graph
        .compiled_passes
        .contains(&ProductionPass::TemporalAa));
    assert_eq!(encoded.graph.associated_encoded_frame_index, None);
    assert_eq!(
        encoded.budgets[1].last_encoded_scope,
        EncodedCapacityScope::SceneTablesAndMaterialBindings
    );
    assert_eq!(
        encoded.budgets[4].last_encoded_scope,
        EncodedCapacityScope::MainAuxiliaryShadowAndFrameUniforms
    );
    let old = renderer
        .scene
        .temporal_aa
        .test_color_inputs()
        .unwrap()
        .clone();
    let sequence = f::submit(a, &context);
    f::settle(&mut renderer, &context);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), Some(sequence));
    query(
        &renderer,
        &ledgers,
        &context,
        "e71-resource-submitted-settled",
    );
    let b = f::encode(&mut renderer, &context, true);
    assert_ne!(
        old.candidate_color().0,
        renderer
            .scene
            .temporal_aa
            .test_color_inputs()
            .unwrap()
            .candidate_color()
            .0
    );
    let held = query(
        &renderer,
        &ledgers,
        &context,
        "e71-resource-held-old-history",
    );
    assert_eq!(held.last_encoded_frame_index, Some(2));
    assert_eq!(renderer.scene.temporal_submitted_sequence(), Some(sequence));
    assert!(
        held.budgets[4].live_charged_bytes > held.budgets[4].last_encoded_current_bytes.unwrap()
    );
    drop(b);
    let canceled = query(&renderer, &ledgers, &context, "e71-resource-canceled");
    assert!(canceled.uploads.canceled_awaiting_retirement > 0);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), Some(sequence));
    let empty = f::encode(&mut renderer, &context, false);
    let no_render = query(&renderer, &ledgers, &context, "e71-resource-no-render");
    assert_eq!(
        no_render.last_encoded_frame_index,
        held.last_encoded_frame_index
    );
    f::submit(empty, &context);
    f::settle(&mut renderer, &context);
    let recovery = f::encode(&mut renderer, &context, true);
    f::submit(recovery, &context);
    f::settle(&mut renderer, &context);
    query(&renderer, &ledgers, &context, "e71-resource-recovery");
    // 旧配对BG snapshot只持五个Texture及一个late Uniform；按实际descriptor复算最后退款。
    let pixels = u64::from(f::EXTENT[0]) * u64::from(f::EXTENT[1]);
    let old_bytes = pixels * (8 + 4 + 4 + 1 + 8) + old.late_uniform().size();
    drop(renderer);
    let retained = ledgers.used();
    assert_eq!(retained[4], old_bytes);
    assert!(retained.iter().enumerate().all(|(i, v)| i == 4 || *v == 0));
    drop(old);
    assert_eq!(
        ledgers.used(),
        [0; 10],
        "保留纯CPU观察值不能延长最后GPU owner寿命"
    );
}
