//! gizmo隐藏时真实selected-only Delta只写Meta32；Game原business颜色保持。
use super::super::{fixture as f, *};
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

pub(super) fn verify(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    before_image: &f::Capture,
) {
    let tables = renderer.scene.instance_buffers.storage_buffers().unwrap();
    let leases = renderer.scene.instance_buffers.storage_leases().unwrap();
    let owners: [(
        wgpu::Buffer,
        crate::canvas_wgpu::resource_budget::ResourceLease,
    ); 4] = std::array::from_fn(|index| (tables[index].clone(), leases[index].clone()));
    let before_meta = f::words(context, &owners[3].0, "e50-selected-meta-before");
    let appearance = f::words(context, &owners[1].0, "e50-selected-appearance-before");
    let lod = renderer.scene.lod.as_ref().unwrap();
    let [selected, _, args] = lod.test_outputs();
    let before_selected = f::words(context, selected, "e50-selected-levels-before");
    let before_args = f::words(context, args, "e50-selected-args-before");
    assert_eq!(renderer.scene.mesh.instances.len(), 1);
    assert_eq!(before_selected[1], 1, "Game的1.2px源合法进入粗层");
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "near".into(),
                selected: Some(true),
                ..Default::default()
            }],
        })
        .unwrap();
    let changed = f::draw(renderer, context, requests);
    let current = renderer.scene.instance_buffers.storage_buffers().unwrap();
    for (old, new) in owners.iter().zip(current) {
        assert_eq!(&old.0, new);
    }
    let metadata = f::words(context, current[3], "e50-selected-meta-after");
    let mut expected = before_meta;
    expected[3] = 2;
    assert_eq!(metadata, expected, "只有合法Meta32 flags变化");
    assert_eq!(
        f::words(context, current[1], "e50-selected-appearance-after"),
        appearance,
        "actual Appearance16不再保存乘过的Tint"
    );
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 32);
    assert_eq!(renderer.diagnostics().uploaded_bounds_bytes, 0);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    // 单对象只有一种边线tone，Scene仍编码LOD；Select按真实交互资格选base0。
    assert!(renderer.scene.mesh.edges_share_tone());
    assert!(renderer.scene.lod_active_views[..3]
        .iter()
        .all(|active| *active));
    verify_lod(renderer, context, &before_args);
    f::equal_rect(
        "e50-selected-game-unchanged",
        &changed,
        before_image,
        requests[1].rect,
    );
    assert_ne!(
        f::rect_bytes(&changed.hdr, requests[2].rect, 8),
        f::rect_bytes(&before_image.hdr, requests[2].rect, 8),
        "Scene真实selected效果保留"
    );
}

fn verify_lod(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, before_args: &[u32]) {
    let lod = renderer.scene.lod.as_ref().unwrap();
    let [selected, _, args] = lod.test_outputs();
    let selected = f::words(context, selected, "e50-selected-levels-after");
    let args = f::words(context, args, "e50-selected-args-after");
    let expected_levels = [0, 1, 0];
    assert_eq!(
        &selected[..3],
        &expected_levels,
        "真实GPU Selected：Scene选中保base0，Game忽略交互保持合法粗1"
    );
    let bins = &renderer.scene.mesh.lod.bins;
    assert_eq!(bins.len(), lod.bin_count() as usize);
    assert!(bins.iter().any(|bin| bin.level == 0));
    assert!(bins.iter().any(|bin| bin.level == 1));
    let stride = bins.len() * 2 * 5;
    for (slot, &level) in expected_levels.iter().enumerate() {
        for (index, bin) in bins.iter().enumerate() {
            assert_eq!(bin.sources, 0..1, "小fixture的完整原来源区间");
            let count = u32::from(bin.level == level);
            for (edge, indices) in [
                (false, &bin.geometry.triangles),
                (true, &bin.geometry.edges),
            ] {
                let first = slot * stride + (index + usize::from(edge) * bins.len()) * 5;
                assert_eq!(
                    &args[first..first + 4],
                    &[indices.end - indices.start, count, indices.start, 0],
                    "view{slot} bin{index} edge={edge}实际Args必须只消费获准层"
                );
            }
        }
    }
    assert_eq!(
        &args[stride..stride * 2],
        &before_args[stride..stride * 2],
        "Game的实际tri/edge Args全部字节保持，不能只证明最终画面相等"
    );
}
