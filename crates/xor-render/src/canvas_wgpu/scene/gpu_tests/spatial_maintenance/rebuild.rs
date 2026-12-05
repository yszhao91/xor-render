//! 每实际帧限定工作，真正GPU替换之后按同版当前bounds预热；旧树不中断。
use super::*;
pub(super) fn verify(
    a: &mut WgpuCanvasRenderer,
    b: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    views: &[RenderCanvasRequest],
) {
    for r in [&mut *a, &mut *b] {
        fixture::move_source(r, "bulk-0", [0.75, 0.5, 0.75]);
    }
    let ai = f::draw(a, context, views);
    let bi = f::draw(b, context, views);
    f::equal("e89-delta-into-view", &ai, &bi);
    assert!(a.diagnostics().spatial.uploaded_node_bytes > 0);
    let original = a.scene.test_spatial_tree_owner().unwrap();
    let mut published = false;
    let mut began = false;
    for frame in 0..128 {
        if frame == 3 {
            for r in [&mut *a, &mut *b] {
                fixture::move_source(r, "bulk-1024", [-0.75, -0.5, 1.]);
            }
        }
        let ai = f::draw(a, context, views);
        let stats = a.diagnostics().spatial;
        assert!(stats.maintenance_work_items <= 512);
        began |= stats.maintenance_work_items > 0;
        if !published && !stats.maintenance_published {
            assert!(original
                .1
                .same_allocation(&a.scene.test_spatial_tree_owner().unwrap().1));
        }
        if frame == 3 || stats.maintenance_published || !stats.maintenance_pending {
            let bi = f::draw(b, context, views);
            f::equal(&format!("e89-build-frame-{frame}"), &ai, &bi);
            observation::same_sets(a, b, context, &format!("e89-build-set-{frame}"));
        }
        if stats.maintenance_published {
            assert!(!published, "一次触发只发布一份新拓扑");
            assert!(stats.maintenance_pending, "未知节点必须等待真实warmup");
            assert!(!original
                .1
                .same_allocation(&a.scene.test_spatial_tree_owner().unwrap().1));
            published = true;
        }
        if published && !stats.maintenance_pending {
            break;
        }
    }
    assert!(
        began && published,
        "必须真实推进并交换GPU树，不能只计CPU计划"
    );
    assert!(!a.diagnostics().spatial.maintenance_pending);
    let ai = f::draw(a, context, views);
    let bi = f::draw(b, context, views);
    f::equal("e89-new-topology-warm", &ai, &bi);
    observation::same_sets(a, b, context, "e89-new-topology-sets");
    observation::coarse(a, context, "e89-new-topology-coarse");
    assert!(a.diagnostics().spatial.maintenance_cpu_capacity_bytes > 0);
    assert!(a.diagnostics().work.multi_draw_indexed_indirect_count_calls > 0);
}
