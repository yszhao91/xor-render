//! ON/OFF使用相同公开资产、质量及调度策略；每一个失败帧保留原始位置。
use super::*;

pub(super) struct Pair {
    pub on: WgpuCanvasRenderer,
    pub off: WgpuCanvasRenderer,
    pub failures: Vec<String>,
}

impl Pair {
    pub fn new(
        device: &wgpu::Device,
        source: &RenderEnvironmentAsset,
        policy: EnvironmentUpdatePolicy,
        quota: u64,
    ) -> Self {
        let (scene, assets) = fixtures::scene(source);
        let mut config = super::super::support::config();
        assert!(
            !config.gpu_occlusion_producer,
            "Default OFF对照不可偷偷启用M1"
        );
        config.environment_update_policy = policy;
        config.environment_budget_bytes = quota;
        let off = super::super::support::renderer_unforced(device, &scene, &assets, config);
        config.gpu_occlusion_producer = true;
        let on = super::super::support::renderer_unforced(device, &scene, &assets, config);
        Self {
            on,
            off,
            failures: Vec::new(),
        }
    }

    pub fn source(&mut self, source: &RenderEnvironmentAsset) {
        let (scene, assets) = fixtures::scene(source);
        for renderer in [&mut self.on, &mut self.off] {
            renderer.set_assets(&assets);
            renderer.set_scene(&scene);
        }
    }

    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
    ) -> (frame::Frame, frame::Frame) {
        let on = frame::record(&mut self.on, device, queue, true, &format!("{label}-on"));
        let off = frame::record(&mut self.off, device, queue, false, &format!("{label}-off"));
        self.failures
            .extend(on.failures.iter().chain(&off.failures).cloned());
        self.failures
            .extend(comparison::compare(label, &on.capture, &off.capture));
        if let (Some(a), Some(b)) = (
            &on.diagnostics.environment.update,
            &off.diagnostics.environment.update,
        ) {
            // 独立renderer有独立DeviceEpoch；各自与实际图精确匹配，跨renderer只比较工作事实。
            let (mut a, mut b) = (a.clone(), b.clone());
            if a.device_epoch == 0 || b.device_epoch == 0 || a.device_epoch == b.device_epoch {
                self.failures
                    .push(format!("{label}两个renderer未隔离真实epoch"));
            }
            a.device_epoch = 0;
            b.device_epoch = 0;
            if a != b {
                self.failures
                    .push(format!("{label} ON/OFF实际进度不同: {a:?}/{b:?}"));
            }
        }
        (on, off)
    }

    pub fn ready(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &RenderEnvironmentAsset,
        label: &str,
    ) -> Option<frame::Frame> {
        for index in 0..512 {
            let (on, off) = self.step(device, queue, &format!("{label}-{index}"));
            if published(&on.diagnostics.environment, source)
                && published(&off.diagnostics.environment, source)
            {
                return Some(on);
            }
        }
        self.failures
            .push(format!("{label} 512次真实提交未完整发布"));
        None
    }

    pub fn check(&mut self, condition: bool, reason: impl Into<String>) {
        if !condition {
            self.failures.push(reason.into());
        }
    }

    pub fn finish(self, label: &str) {
        super::super::support::save_report(
            label,
            serde_json::json!({
                "failures": self.failures, "producer_query_enabled": false,
                "quality_or_cost_complete": false,
                "scope": "public Canvas actual HDR/Color, graph, producer and current-frame query",
            }),
        );
        assert!(
            self.failures.is_empty(),
            "{label} 联合GPU合同失败位置={:?}",
            self.failures
        );
    }
}

pub(super) fn published(env: &EnvironmentDiagnostics, source: &RenderEnvironmentAsset) -> bool {
    env.ready
        && env.update.as_ref().is_none_or(|u| {
            u.candidate.is_none()
                && u.active.as_ref().is_some_and(|a| {
                    a.content_id == source.content_id() && a.revision == source.revision()
                })
        })
}
