//! 闭合设备的原生Count与固定MDI必须分别产生实际绘制，验收逐个检查指定的消费Pass。
use super::super::WgpuCanvasRenderer;
use crate::production::ProductionPass;
use xor_gpu::{GpuContext, IndexedIndirectCountReason};

pub(in crate::canvas_wgpu::scene::gpu_tests) fn verify(
    context: &GpuContext,
    renderer: &WgpuCanvasRenderer,
    consumers: &[ProductionPass],
) {
    let support = context.indexed_indirect_count_support();
    let native = match support.reason() {
        IndexedIndirectCountReason::Supported => true,
        IndexedIndirectCountReason::Dx12FirstInstanceUnavailable => {
            assert_eq!(context.adapter().get_info().backend, wgpu::Backend::Dx12);
            false
        }
        reason => panic!("专项设备的多绘制准入未满足：{reason:?}"),
    };
    let diagnostics = renderer.diagnostics();
    assert!(context.supports_multi_draw_indexed_indirect());
    assert_eq!(diagnostics.capabilities.gpu_multi_draw_count, native);
    assert_eq!(
        diagnostics.passes.contains(&ProductionPass::GpuDrawCount),
        native
    );
    if !native {
        assert_eq!(diagnostics.work.multi_draw_indexed_indirect_count_calls, 0);
    }
    for consumer in consumers {
        let work = &diagnostics
            .cpu_pass_timings
            .iter()
            .find(|timing| timing.pass == *consumer)
            .unwrap_or_else(|| panic!("缺少实际消费Pass {consumer:?}"))
            .work;
        if native {
            assert!(
                work.multi_draw_indexed_indirect_count_calls > 0
                    && work.multi_draw_count_max_argument_commands > 0,
                "{consumer:?} 未消费GPU Count命令：{work:?}"
            );
        } else {
            assert!(
                work.multi_draw_indexed_indirect_calls > 0 && work.multi_draw_argument_commands > 0,
                "{consumer:?} 未消费固定多绘制命令：{work:?}"
            );
        }
    }
}
