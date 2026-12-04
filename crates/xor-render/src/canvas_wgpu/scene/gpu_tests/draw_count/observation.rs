//! 实际source/Count/BG观察始终成对持原lease；同一实际Context域内比较wgpu句柄。
use super::{fixture as f, *};
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::{draw_count::GpuDrawCount, visibility::lod::LodFrameBindings},
};
type Owner = (wgpu::Buffer, ResourceLease);

pub(super) fn count(renderer: &WgpuCanvasRenderer) -> Option<&GpuDrawCount> {
    if renderer.scene.lod_enabled {
        renderer.scene.lod.as_ref().and_then(|v| v.draw_count())
    } else {
        renderer
            .scene
            .visibility
            .as_ref()
            .and_then(|v| v.scene.as_ref())
            .and_then(|v| v.draw_count())
    }
}

pub(super) fn source(renderer: &WgpuCanvasRenderer) -> Owner {
    let (buffer, lease) = if renderer.scene.lod_enabled {
        renderer.scene.lod.as_ref().unwrap().draw_count_args()
    } else {
        renderer
            .scene
            .visibility
            .as_ref()
            .unwrap()
            .scene
            .as_ref()
            .unwrap()
            .draw_count_args()
    };
    (buffer.clone(), lease.clone())
}

pub(super) struct Owners {
    pub(super) source: Owner,
    count: Option<([Owner; 7], wgpu::BindGroup)>,
    lod: Option<([Owner; 11], LodFrameBindings)>,
}
impl Owners {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        Self {
            source: source(renderer),
            count: count(renderer).map(|v| (v.test_buffers(), v.test_bindings())),
            lod: renderer
                .scene
                .lod
                .as_ref()
                .map(|v| (v.test_allocation_owners(), v.test_frame_bindings().unwrap())),
        }
    }
    pub(super) fn same(&self, renderer: &WgpuCanvasRenderer) {
        let current = Self::new(renderer);
        same(&self.source, &current.source);
        match (&self.count, &current.count) {
            (Some((a, bg)), Some((b, new_bg))) => {
                assert_eq!(bg, new_bg);
                for (a, b) in a.iter().zip(b) {
                    same(a, b);
                }
            }
            (None, None) => (),
            _ => panic!("稳态不得改变获准Count存在性"),
        }
        match (&self.lod, &current.lod) {
            (Some((a, bg)), Some((b, new_bg))) => {
                assert!(bg.test_same_groups(new_bg));
                for (a, b) in a.iter().zip(b) {
                    same(a, b);
                }
            }
            (None, None) => (),
            _ => panic!("稳态不得改变LOD owner"),
        }
    }
    pub(super) fn replaced(&self, renderer: &WgpuCanvasRenderer) {
        let current = Self::new(renderer);
        different(&self.source, &current.source);
        if let (Some((a, bg)), Some((b, new_bg))) = (&self.count, &current.count) {
            assert_ne!(bg, new_bg);
            for (a, b) in a.iter().zip(b) {
                different(a, b);
            }
        }
    }
    pub(super) fn read_count(
        &self,
        context: &Arc<GpuContext>,
        label: &str,
    ) -> Option<[Vec<u32>; 7]> {
        self.count.as_ref().map(|(owners, _)| {
            std::array::from_fn(|i| f::words(context, &owners[i].0, &format!("{label}-buffer{i}")))
        })
    }
}
fn same(a: &Owner, b: &Owner) {
    assert_eq!(a.0, b.0);
    assert!(a.1.same_allocation(&b.1));
}
fn different(a: &Owner, b: &Owner) {
    assert_ne!(a.0, b.0);
    assert!(!a.1.same_allocation(&b.1));
}

pub(super) fn verify(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> u64 {
    let source = source(actual);
    let raw = f::words(context, &source.0, &format!("{label}-original-args"));
    assert_eq!(
        raw,
        f::words(
            context,
            &self::source(reference).0,
            &format!("{label}-fixed-args")
        ),
        "Count不能写producer原Args；五word必须与同Context固定MDI逐字相同"
    );
    let visible = if actual.scene.lod_enabled {
        actual.scene.lod.as_ref().unwrap().test_outputs()[1]
    } else {
        actual.scene.visibility.as_ref().unwrap().test_outputs().1
    };
    let reference_visible = if reference.scene.lod_enabled {
        reference.scene.lod.as_ref().unwrap().test_outputs()[1]
    } else {
        reference
            .scene
            .visibility
            .as_ref()
            .unwrap()
            .test_outputs()
            .1
    };
    assert_eq!(
        f::words(context, visible, &format!("{label}-visible")),
        f::words(
            context,
            reference_visible,
            &format!("{label}-fixed-visible")
        )
    );
    if let Some(lod) = actual.scene.lod.as_ref() {
        let fixed = reference.scene.lod.as_ref().unwrap();
        assert_eq!(
            f::words(context, lod.test_outputs()[0], &format!("{label}-selected")),
            f::words(
                context,
                fixed.test_outputs()[0],
                &format!("{label}-fixed-selected")
            )
        );
        super::history::verify(actual, reference, context, label);
    }
    let work = &actual.diagnostics().work;
    let authorized = context
        .indexed_indirect_count_support()
        .max_count()
        .is_some();
    assert_eq!(count(actual).is_some(), authorized);
    assert!(count(reference).is_none());
    assert_eq!(
        reference
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls,
        0
    );
    if let Some(count) = count(actual) {
        assert!(work.multi_draw_indexed_indirect_count_calls > 0);
        if raw
            .as_chunks::<5>()
            .0
            .iter()
            .any(|row| row[0] > 0 && row[1] > 0)
        {
            assert!(
                raw.as_chunks::<5>()
                    .0
                    .iter()
                    .any(|row| row[0] > 0 && row[1] > 0 && row[4] > 0),
                "第二view非零first_instance真实消费，不能用packed ordinal替代"
            );
        }
        super::packed::verify(
            count,
            context,
            &raw,
            &actual.scene.draw_count_active_views,
            label,
        )
    } else {
        assert_eq!(work.multi_draw_indexed_indirect_count_calls, 0);
        assert!(work.multi_draw_indexed_indirect_calls > 0);
        0
    }
}

/// finite帧的实际完成查询与CPU编码成本；不把等待/命令减少换算成FPS。
pub(super) fn draw_cost(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    views: &[RenderCanvasRequest],
    label: &str,
) -> f::Capture {
    let start = web_time::Instant::now();
    let pending = f::encode(renderer, context, views).unwrap();
    let encode_ns = start.elapsed().as_nanos();
    let image = pending.submit(context);
    renderer
        .scene
        .gpu_timer
        .collect_ready_results(context.device());
    let samples = renderer.scene.gpu_timer.take_samples();
    let has_count = samples.iter().any(|s| {
        s.passes
            .iter()
            .any(|p| p.pass == crate::production::ProductionPass::GpuDrawCount)
    });
    f::json(
        label,
        serde_json::json!({"schema":"XOR_DRAW_COUNT_FINITE_COST_V1",
        "cpu_frame_encode_ns":encode_ns,"gpu_completed_samples":samples,
        "count_parent_measured":has_count,"actual_diagnostics":renderer.diagnostics(),
        "logical_capacity":count(renderer).map(|v|v.memory()),
        "fixture_effective_max_count":count(renderer).map(|v|v.catalog().max_count),
        "actual_device_count_support":format!("{:?}",context.indexed_indirect_count_support()),
        "claim":"人为cap3的正确性夹具有限成本；非默认实际cap性能策略；无样本保持未测；无FPS/收益结论"}),
    );
    image
}
