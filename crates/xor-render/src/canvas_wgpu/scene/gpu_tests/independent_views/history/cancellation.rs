//! 单独取消唯一真实Delta帧；中间不提交读回或NoRender，保留全取消恢复的GPU合同。
use super::super::{fixture as f, *};
use super::{observation, State};
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate, CanvasLayerMask,
};

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    requests: &[RenderCanvasRequest],
) -> f::Capture {
    let owners = actual.scene.lod.as_ref().unwrap().test_allocation_owners();
    let groups = actual
        .scene
        .lod
        .as_ref()
        .unwrap()
        .test_frame_bindings()
        .unwrap();
    let tables = actual.scene.instance_buffers.storage_buffers().unwrap();
    let leases = actual.scene.instance_buffers.storage_leases().unwrap();
    let metadata = (tables[3].clone(), leases[3].clone());
    let before_meta = f::words(context, &metadata.0, "e50-history-cancel-meta-before");
    let before = State::read(actual, context, "e50-history-cancel-before");

    let layers = CanvasLayerMask::from_bits(1 | (1 << 31));
    scene.objects[0].layers = layers;
    let revision = actual.scene_revision();
    actual
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: scene.objects[0].id.clone(),
                layers: Some(layers),
                ..Default::default()
            }],
        })
        .unwrap();
    let canceled = f::encode(actual, context, requests).unwrap();
    assert_eq!(actual.diagnostics().uploaded_instance_bytes, 32);
    assert_eq!(actual.diagnostics().uploaded_bounds_bytes, 0);
    assert!(!actual.diagnostics().scene_mesh_rebuilt);
    observation::same_owners(actual, &owners);
    assert_eq!(
        &metadata.0,
        actual.scene.instance_buffers.storage_buffers().unwrap()[3],
        "层Delta编码复用实际Meta32 owner"
    );
    assert!(groups.test_same_groups(
        &actual
            .scene
            .lod
            .as_ref()
            .unwrap()
            .test_frame_bindings()
            .unwrap()
    ));
    // 唯一新Pending直接丢弃；此处不插入任何提交或间接GPU读回。
    drop(canceled);
    let recovered = f::draw(actual, context, requests);
    let state = State::read(actual, context, "e50-history-recovered");
    state.assert_rows();
    let current = actual.scene.lod.as_ref().unwrap().test_allocation_owners();
    assert_ne!(&owners[10].0, &current[10].0, "全取消实际重建历史Buffer");
    assert!(
        !owners[10].1.same_allocation(&current[10].1),
        "新历史Buffer必须携带新的实际分配票据"
    );
    assert!(!groups.test_same_groups(
        &actual
            .scene
            .lod
            .as_ref()
            .unwrap()
            .test_frame_bindings()
            .unwrap()
    ));
    let tables = actual.scene.instance_buffers.storage_buffers().unwrap();
    let new_metadata = tables[3];
    assert_ne!(&metadata.0, new_metadata, "权威恢复实际重建对象Meta32表");
    assert!(!metadata
        .1
        .same_allocation(actual.scene.instance_buffers.storage_leases().unwrap()[3]));
    let references = f::words(context, tables[2], "e50-history-recovered-references");
    assert_ne!(references[2], before_meta[2], "恢复获准新的实际身份scope");
    assert_ne!(references[2], 0);
    let mut expected_meta = before_meta.clone();
    // 身份域由获准恢复生成；实际DrawRef与Meta必须严格配对，其余字节由权威输入决定。
    expected_meta[2] = references[2];
    expected_meta[4] = layers.bits();
    assert_eq!(
        f::words(context, new_metadata, "e50-history-recovered-meta"),
        expected_meta,
        "恢复采用权威Delta的完整32位层，最高bit不能丢失"
    );
    assert_eq!(
        f::words(context, &metadata.0, "e50-history-cancel-old-meta"),
        before_meta,
        "未提交的Meta Copy不能写入旧实际对象表"
    );
    assert_eq!(
        f::words(context, &owners[10].0, "e50-history-cancel-old-history"),
        before.history,
        "未提交Select不能推进旧实际GPU历史"
    );

    let mut fresh = f::renderer(context, scene, assets, config);
    fresh.set_gizmo_mode(CanvasGizmoMode::Hidden);
    let expected = f::draw(&mut fresh, context, requests);
    for (slot, request) in requests.iter().enumerate() {
        f::equal_rect(
            &format!("e50-history-recovery-view{slot}"),
            &recovered,
            &expected,
            request.rect,
        );
    }
    recovered
}
