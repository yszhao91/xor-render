//! 唯一真实Pending全取消，无中间观察/submit，恢复由权威lighting层及灯mask装配。
use super::{
    super::{fixture as f, *},
    delta, fresh, owners,
};
pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) {
    let old = owners::Owners::new(actual);
    let old_meta = f::words(context, &old.tables[3].0, "e51-cancel-meta-before");
    let old_light = f::words(context, &old.light.0, "e51-cancel-light-before");
    let old_lod = actual.scene.lod.as_ref().unwrap().test_allocation_owners();
    let history = f::words(context, &old_lod[10].0, "e51-cancel-history-before");
    scene.objects[0].lighting_layers = CanvasLayerMask::from_bits(1 | (1 << 31));
    delta(actual, &scene.objects[0]);
    scene.lights[1].illumination_mask = CanvasLayerMask::NONE;
    actual.set_scene(scene);
    let pending = f::encode(actual, context).unwrap();
    // 这个区间不允许GPU读回/隐式queue submit，把全部未提交Copy真正取消。
    drop(pending);
    let restored = f::draw(actual, context);
    let buffers = actual.scene.instance_buffers.storage_buffers().unwrap();
    assert_ne!(&old.tables[3].0, buffers[3], "全取消真实Meta资源重建");
    assert_ne!(
        &old.light.0, &actual.scene.local_lighting.table.buffer,
        "全取消真实Light资源重建"
    );
    let new_lod = actual.scene.lod.as_ref().unwrap().test_allocation_owners();
    assert_ne!(old_lod[10].0, new_lod[10].0, "全取消真实history重建");
    assert!(!old_lod[10].1.same_allocation(&new_lod[10].1));
    assert_eq!(
        f::words(context, &old.tables[3].0, "e51-cancel-old-meta"),
        old_meta,
        "取消Copy不修改旧Meta"
    );
    assert_eq!(
        f::words(context, &old.light.0, "e51-cancel-old-light"),
        old_light,
        "取消Copy不修改旧Light"
    );
    assert_eq!(
        f::words(context, &old_lod[10].0, "e51-cancel-old-history"),
        history,
        "未提交Select不推进旧GPU历史"
    );
    super::super::observation::payload(actual, context, scene, "e51-recovery-meta", false);
    super::super::clusters::rows(actual, context, scene, "e51-recovery-light");
    fresh(
        context,
        scene,
        assets,
        config,
        &restored,
        "e51-recovery-fresh",
    );
}
