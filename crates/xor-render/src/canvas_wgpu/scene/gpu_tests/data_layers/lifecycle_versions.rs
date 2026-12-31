//! COW后实际旧CommandBuffer字节与全部取消恢复；不拿CPU计划当GPU资源寿命证明。
use super::lifecycle_support as support;
use super::*;
use crate::canvas_wgpu::scene::gpu_tests::instance_storage::{
    metadata_offset, META_BYTES, META_WORDS,
};

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    restored: &fixture::Capture,
) {
    // 先编码实际Meta Copy及旧帧，再增长真实对象表使Meta COW；提交旧命令仍读完整旧行。
    let original = support::metadata(actual, context, "layers-life-old-reader-before");
    let old = support::Owners::new(actual);
    let mut held = fixture::encode(actual, context).unwrap();
    let old_meta = &old.tables[3].0;
    let readback = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("E49旧CommandBuffer的实际Meta48读回"),
        size: old_meta.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    held.encoder
        .copy_buffer_to_buffer(old_meta, 0, &readback, 0, old_meta.size());
    let mut grown = scene.clone();
    let prototype = scene.objects[0].clone();
    for index in 0..9 {
        let mut object = prototype.clone();
        object.id = format!("growth-{index}");
        object.position[0] = 10.0 + index as f32;
        grown.objects.push(object);
    }
    actual.set_scene(&grown);
    fixture::draw(actual, context);
    assert_ne!(
        old_meta,
        actual.scene.instance_buffers.storage_buffers().unwrap()[3],
        "真实扩容必须产生新的Meta Buffer"
    );
    let old_capture = held.submit(context);
    fixture::equal("layers-life-old-frame", &old_capture, restored);
    let bytes = support::read_mapped(context, &readback);
    super::super::image::save(
        "layers-life-old-command-meta",
        "u32le",
        bytemuck::cast_slice(&bytes),
    );
    super::super::image::save("layers-life-old-command-meta","json",&serde_json::to_vec_pretty(&serde_json::json!({"stride":META_BYTES,"expected_words":original,"actual_words":bytes,"new_meta_buffer":true})).unwrap());
    assert_eq!(bytes, original, "旧实际命令保留原Meta48全部字节");
    drop(old);

    // 全部未提交帧取消：恢复必须来自权威snapshot的完整层，不能恢复旧mask或丢最高bit。
    fixture::mask(&mut grown, 0);
    actual.set_scene(&grown);
    let canceled = fixture::encode(actual, context).unwrap();
    let prior = support::Owners::new(actual);
    drop(canceled);
    fixture::draw(actual, context);
    assert_ne!(
        &prior.tables[3].0,
        actual.scene.instance_buffers.storage_buffers().unwrap()[3],
        "全取消后必须实际重建Scene表"
    );
    let recovered = support::metadata(actual, context, "layers-life-recovered-meta");
    let rows = usize::try_from(actual.scene.instance_buffers.lod_input_rows()[0]).unwrap();
    let recovered = &recovered[..rows.checked_mul(META_WORDS).unwrap()];
    let live: Vec<_> = recovered
        .as_chunks::<META_WORDS>()
        .0
        .iter()
        .filter(|row| row[1] == 1)
        .collect();
    assert_eq!(
        live.len(),
        grown.objects.len(),
        "恢复必须实际重建全部对象身份"
    );
    assert!(live
        .iter()
        .all(|row| row[4] == 1 << 31 && row[5..8] == [1, 0, 0]));
    // 恢复可以重排槽位，按真实绘制引用逐个核对业务对象的独立覆盖种子。
    let refs = fixture::words(
        context,
        actual.scene.instance_buffers.storage_buffers().unwrap()[2],
        "layers-life-recovered-refs",
    );
    for (draw, id) in actual.scene.mesh.instance_objects.iter().enumerate() {
        let first = metadata_offset(&refs, draw);
        let id = id.as_deref().expect("本场景只含业务对象");
        assert_eq!(
            &recovered[first + 8..first + META_WORDS],
            &crate::canvas_wgpu::scene::alpha_coverage::stable_seed(id)
        );
    }
    let (selected, history, params, stride) =
        support::state(actual, context, "layers-life-recovered-zero");
    assert_eq!(selected[0], 0);
    assert_eq!(
        support::history_row(&history, &params, stride, grown.objects.len(), 0),
        &[0; 8]
    );
    let mut reference = fixture::renderer(context, &grown, assets, config);
    let expected = fixture::draw(&mut reference, context);
    let actual_image = fixture::draw(actual, context);
    fixture::equal(
        "layers-life-recovery-authoritative-zero",
        &actual_image,
        &expected,
    );
}
