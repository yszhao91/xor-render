//! 从实际288B材质采样Uniform观察原48B驻留头；压缩不改其导数数学。
use super::{fixture as f, *};
pub(super) fn verify(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    first: u32,
    label: &str,
) {
    let words = super::super::texture_residency::sampling_probe::words(renderer, context, label);
    let expected = [
        vec![1.0_f32.to_bits(); 10],
        vec![
            0,
            super::super::texture_residency::sampling_probe::FIVE_SLOT_READS,
        ],
    ]
    .concat();
    assert_eq!(
        words, expected,
        "8×8作者first{first}各轴POT尺度均1；没有把BC块维度当texel"
    );
    let cache = renderer.scene.materials.as_ref().unwrap();
    assert_eq!(cache.sampling_capacity_bytes(), 288);
    let owners = cache.test_sampling_owners();
    assert_eq!(owners.len(), 1, "两个材质BG按完整288B值键共享真实owner");
    assert_eq!(owners[0].0.size(), 288);
    assert_eq!(owners[0].1.bytes(), 288);
    f::json(
        &format!("{label}-owner"),
        serde_json::json!({"actual_bytes":owners[0].0.size(),
        "actual_fee":owners[0].1.bytes(),"actual_allocation_id":owners[0].1.id(),"actual_words":words}),
    );
}
