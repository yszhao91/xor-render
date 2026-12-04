//! 斜边实际被过滤、低对比均匀区及不透明Alpha；不以变化量声称普适质量改善。
use super::super::target_budget::support::uniform_bytes;
use super::{fixture::*, *};

#[test]
#[ignore = "真实GPU：公开Canvas三角斜边/均匀内部、实际Tone→FXAA与4WH附件/alpha合同"]
fn public_fxaa_filters_sloped_edges_and_preserves_flat_opaque_interiors() {
    let (device, queue) = device(false);
    let request = request(
        "AA斜边",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Scene3D,
    );
    let mut off = renderer(&device, SpatialAaMode::Disabled, u64::MAX);
    let mut on = renderer(&device, SpatialAaMode::Fxaa, u64::MAX);
    let original = capture(&mut off, &device, &queue, std::slice::from_ref(&request));
    let filtered = capture(&mut on, &device, &queue, std::slice::from_ref(&request));
    let (bytes, aa, tone, stride) = off.scene.post.test_optional_allocations();
    assert_eq!((bytes, aa, tone), (u64::from(stride) * 16, false, false));
    let (bytes, aa, tone, stride) = on.scene.post.test_optional_allocations();
    assert_eq!((bytes, aa, tone), (u64::from(stride) * 16, true, true));
    let changed = original
        .as_chunks::<4>()
        .0
        .iter()
        .zip(filtered.as_chunks::<4>().0.iter())
        .filter(|(a, b)| (0..3).any(|axis| a[axis].abs_diff(b[axis]) > 2))
        .count();
    assert!(changed > 16, "斜边必须真正被过滤，不是未接线的模式名");
    for y in 32..43 {
        for x in 26..38 {
            let index = (y * 64 + x) * 4;
            for axis in 0..3 {
                assert!(
                    filtered[index + axis].abs_diff(original[index + axis]) <= 1,
                    "远离边缘的平坦内部不能模糊/误编码"
                );
            }
        }
    }
    assert!(filtered.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    let facts = on.diagnostics();
    assert_eq!(facts.passes.last(), Some(&ProductionPass::SpatialAa));
    assert_eq!(
        facts.frame_target_memory.spatial_aa_capacity_bytes,
        4 * 64 * 64
    );
    assert_eq!(
        facts.frame_target_memory.current_capacity_bytes,
        uniform_bytes(&on) + 16 * 64 * 64 + 12
    );
    assert_eq!(facts.frame_target_memory.resource_count, 5);
    assert_eq!(
        facts.frame_upload_bytes - off.diagnostics().frame_upload_bytes,
        16
    );
    assert!(off.scene.targets.as_ref().unwrap().perceptual.is_none());
    super::super::image::save("aa-sloped-original", "rgba", &original);
    save("aa-sloped-filtered", &on, &filtered);
}
