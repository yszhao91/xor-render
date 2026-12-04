//! 实际Args/visible/selected与224B参数回读；去除的仅是各view已知输出区间基址。
use super::*;

pub(super) struct Snapshot {
    args: Vec<u32>,
    visible: Vec<u32>,
    selected: Option<Vec<u32>>,
    bins: usize,
    candidates: u32,
    sources: usize,
}
impl Snapshot {
    pub(super) fn read(
        context: &Arc<GpuContext>,
        renderer: &WgpuCanvasRenderer,
        label: &str,
    ) -> Self {
        let (args, visible, selected, bins, candidates) = if let Some(lod) = &renderer.scene.lod {
            let [selected, visible, args] = lod.test_outputs();
            let (params, stride) = lod.test_history_params();
            let words = fixture::words(context, params, &format!("{label}-params224"));
            let requests = fixture::views();
            // 实际合同可为fresh单view或共享四view；写入active行均观察同源mask/policy。
            for (slot, active) in renderer
                .scene
                .lod_active_views
                .iter()
                .enumerate()
                .filter(|(_, active)| **active)
            {
                let first = slot * stride as usize / 4;
                assert_eq!(words[first + 18], slot as u32, "实际224B output slot");
                assert_eq!(words[first + 47] & !1, 0, "无未定义policy位");
                if label.ends_with("shared") {
                    assert_eq!(
                        words[first + 46],
                        requests[slot].view_camera.unwrap().camera.cull_mask.bits()
                    );
                    assert_eq!(
                        words[first + 47],
                        u32::from(requests[slot].profile == RenderCanvasProfile::Game)
                    );
                }
                assert!(*active);
            }
            (
                args,
                visible,
                Some(fixture::words(
                    context,
                    selected,
                    &format!("{label}-selected"),
                )),
                renderer.scene.mesh.lod.bins.len(),
                lod.candidate_count(),
            )
        } else {
            let (args, visible, bins, candidates) =
                renderer.scene.visibility.as_ref().unwrap().test_outputs();
            (args, visible, None, bins as usize, candidates)
        };
        Self {
            args: fixture::words(context, args, &format!("{label}-args")),
            visible: fixture::words(context, visible, &format!("{label}-visible")),
            selected,
            bins,
            candidates,
            sources: renderer.scene.mesh.instances.len(),
        }
    }

    pub(super) fn compare_view(&self, fresh: &Self, slot: usize) {
        assert_eq!(self.bins, fresh.bins);
        assert_eq!(self.candidates, fresh.candidates);
        let stride = self.bins * 2 * 5;
        for command in 0..self.bins * 2 {
            let a = &self.args[slot * stride + command * 5..slot * stride + command * 5 + 5];
            let r = &fresh.args[command * 5..command * 5 + 5];
            assert_eq!(&a[..4], &r[..4], "view{slot} command{command}真实参数");
            assert_eq!(
                a[4],
                r[4] + slot as u32 * self.candidates,
                "真实全局first_instance"
            );
            let n = a[1] as usize;
            assert_eq!(
                &self.visible[a[4] as usize..a[4] as usize + n],
                &fresh.visible[r[4] as usize..r[4] as usize + n],
                "view{slot} command{command}原来源draw引用"
            );
        }
        if let (Some(actual), Some(reference)) = (&self.selected, &fresh.selected) {
            assert_eq!(
                &actual[slot * self.sources..(slot + 1) * self.sources],
                &reference[..self.sources]
            );
        }
    }
}
