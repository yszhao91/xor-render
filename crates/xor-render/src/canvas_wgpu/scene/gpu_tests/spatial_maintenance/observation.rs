//! 原Args/Visible/真正root任务回读；观察不参与生产筛选。
use super::*;
pub(super) fn words(context: &Arc<xor_gpu::GpuContext>, buffer: &wgpu::Buffer) -> Vec<u32> {
    super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        buffer,
        0,
        buffer.size(),
    )
}
fn sets(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
) -> [BTreeSet<String>; 2] {
    let (args, visible, bins) = if renderer.scene.lod_enabled {
        let [_, v, a] = renderer.scene.lod.as_ref().unwrap().test_outputs();
        (a, v, renderer.scene.mesh.lod.bins.len())
    } else {
        let (a, v, bins, _) = renderer.scene.visibility.as_ref().unwrap().test_outputs();
        (a, v, bins as usize)
    };
    let args = words(context, args);
    let visible = words(context, visible);
    std::array::from_fn(|slot| {
        (0..bins)
            .flat_map(|bin| {
                let row = &args[(slot * bins * 2 + bin) * 5..][..5];
                visible[row[4] as usize..row[4] as usize + row[1] as usize]
                    .iter()
                    .map(|draw| {
                        renderer.scene.mesh.instance_objects[*draw as usize]
                            .as_ref()
                            .unwrap()
                            .clone()
                    })
            })
            .collect()
    })
}
pub(super) fn same_sets(
    a: &WgpuCanvasRenderer,
    b: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) {
    let actual = sets(a, context);
    let expected = sets(b, context);
    assert_eq!(
        actual, expected,
        "{label}真实Main原source集合与refit基图一致"
    );
    super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "visible_sources":actual,"diagnostics":a.diagnostics(),"performance":null
        }))
        .unwrap(),
    );
}
pub(super) fn coarse(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) {
    let tree = renderer.scene.test_spatial_tree_owner().unwrap();
    let frame = renderer.scene.test_spatial_frame_owner().unwrap();
    assert!(tree.1.same_allocation(&frame.2));
    assert!(!tree.1.same_allocation(&frame.1));
    let source = words(context, &tree.0);
    let packed = words(context, &frame.0);
    assert_eq!(&source[..6], &packed[..6]);
    assert_eq!(&source[7..], &packed[7..source.len()]);
    assert_eq!(packed[6] as u64 * 4, tree.1.bytes());
    assert_eq!(
        renderer.diagnostics().spatial.coarse_frame_copy_bytes,
        tree.1.bytes() - 4
    );
    assert!(renderer.diagnostics().spatial.coarse_roots_rejected > 0);
    let roots = source[3] as usize;
    let visibility = renderer.scene.visibility.as_ref().unwrap();
    for slot in 0..2 {
        let row = source.len() + slot * (roots + 1);
        assert_eq!(packed[row], frame.3[slot]);
        let selected = &packed[row + 1..row + 1 + packed[row] as usize];
        assert!(selected.windows(2).all(|p| p[0] < p[1]));
        let (stats, offset, bytes) = visibility.test_spatial_stats(slot as u32);
        let stats = super::super::visibility::read_buffer(
            context.device(),
            context.queue(),
            stats,
            offset,
            bytes,
        );
        for (root, stat) in stats.as_chunks::<4>().0.iter().enumerate() {
            if !selected.contains(&(root as u32)) {
                assert_eq!(*stat, [0; 4], "未选root不留旧统计且GPU没有访问");
            }
        }
    }
    let layout = renderer.scene.graph.spatial_coarse_layout();
    assert!(layout.enabled());
    let source_desc = layout.source().unwrap();
    let frame_desc = layout.frame().unwrap();
    assert_eq!(source_desc.allocation_id, tree.1.id());
    assert_eq!(frame_desc.allocation_id, frame.1.id());
    super::super::image::save(label, "u32le", bytemuck::cast_slice(&packed));
}
