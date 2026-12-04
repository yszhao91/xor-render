//! 回读原source Args/Visible与实际bounds；不参与生产查询。
use super::*;
pub(super) fn words(
    context: &Arc<xor_gpu::GpuContext>,
    buffer: &wgpu::Buffer,
    label: &str,
) -> Vec<u32> {
    super::super::data_layers::fixture::words(context, buffer, label)
}
pub(super) fn sets(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) -> [BTreeSet<String>; 2] {
    let (args, visible, bins) = if renderer.scene.lod_enabled {
        let [_, v, a] = renderer.scene.lod.as_ref().unwrap().test_outputs();
        (a, v, renderer.scene.mesh.lod.bins.len())
    } else {
        let (a, v, b, _) = renderer.scene.visibility.as_ref().unwrap().test_outputs();
        (a, v, b as usize)
    };
    let a = words(context, args, &format!("{label}-args"));
    let v = words(context, visible, &format!("{label}-visible"));
    std::array::from_fn(|slot| {
        (0..bins)
            .flat_map(|bin| {
                let row = &a[(slot * bins * 2 + bin) * 5..][..5];
                v[row[4] as usize..row[4] as usize + row[1] as usize]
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
pub(super) fn verify(
    actual: &WgpuCanvasRenderer,
    baseline: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    before: &[BTreeSet<String>; 2],
    label: &str,
) {
    let after = sets(actual, context, label);
    for slot in 0..2 {
        assert!(after[slot].is_subset(&before[slot]));
    }
    assert!(before[0].contains("hidden") && before[0].contains("hidden-other"));
    assert!(
        !after[0].contains("hidden") && !after[0].contains("hidden-other"),
        "真实不可见源须从Main的间接Args集合删除"
    );
    assert!(
        after[1].contains("hidden") && after[1].contains("hidden-other"),
        "第二view不含wall，不能借第一view深度"
    );
    for id in ["unknown", "near-contact", "large-offscreen", "far-contact"] {
        assert!(after[0].contains(id), "{id}保守保留");
    }
    assert_eq!(actual.diagnostics().occlusion_producer.query_view_count, 2);
    assert!(actual.diagnostics().occlusion_producer.query_enabled);
    assert!(!baseline.diagnostics().occlusion_producer.query_enabled);
    assert!(baseline.scene.occlusion_consumer.program.is_none());
    let passes = &actual.diagnostics().passes;
    let pos = |p| passes.iter().position(|k| *k == p).unwrap();
    if actual.scene.lod_enabled {
        // 独立LOD替代普通Visibility；验证实际消费者，不要求不存在的Pass。
        assert!(!passes.contains(&ProductionPass::GpuVisibility));
        assert!(pos(ProductionPass::HzbBuild) < pos(ProductionPass::GpuMeshLod));
    } else {
        assert!(pos(ProductionPass::HzbBuild) < pos(ProductionPass::GpuVisibility));
    }
    let bounds = words(
        context,
        actual.scene.instance_buffers.bounds_buffer().unwrap(),
        &format!("{label}-bounds"),
    );
    let refs = words(
        context,
        actual.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-refs"),
    );
    for (draw, id) in actual.scene.mesh.instance_objects.iter().enumerate() {
        let slot = refs[draw * 4] as usize;
        if id.as_deref() == Some("unknown") {
            assert!(
                f32::from_bits(bounds[slot * 8 + 7]) < 0.,
                "动态来源不能借静态误差证明"
            );
        }
    }
    super::super::image::save(&format!("{label}-contract"),"json",&serde_json::to_vec_pretty(&serde_json::json!({"before":before,"after":after,"diagnostics":actual.diagnostics(),"performance":null,"cross_driver_raster_proof":"OPEN"})).unwrap());
}
