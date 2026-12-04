//! 原构造调用的单次CPU墙钟归因；复用显式开关，不持有GPU、作者或逐帧历史。
use web_time::Instant;
mod details;
use details::{Branch, ConstructorDetails, FactorySample};

#[derive(serde::Serialize)]
struct Sample {
    phase: &'static str,
    wall_ms: f64,
}

#[derive(serde::Serialize)]
struct PipelineSample {
    kind: &'static str,
    name: &'static str,
    wall_ms: f64,
}

#[derive(serde::Serialize)]
struct PipelineBranches {
    legacy: bool,
    visible: bool,
    visible_surface_deferred: bool,
    direct_surface_deferred: bool,
    shadow_cascades: bool,
}

pub(in crate::canvas_wgpu) struct CreationTiming {
    started: Option<Instant>,
    source: serde_json::Value,
    samples: Vec<Sample>,
    pipeline_samples: Option<Vec<PipelineSample>>,
    pipeline_branches: Option<PipelineBranches>,
    constructor_details: Option<ConstructorDetails>,
}

impl CreationTiming {
    pub(in crate::canvas_wgpu) fn begin(
        context: Option<&xor_gpu::GpuContext>,
        format: wgpu::TextureFormat,
        samples: u32,
        config: crate::production::ProductionRendererConfig,
        cpu_profile_supplied: bool,
    ) -> Self {
        if std::env::var_os("XOR_MODEL_TIMING").is_none() {
            return Self {
                started: None,
                source: serde_json::Value::Null,
                samples: Vec::new(),
                pipeline_samples: None,
                pipeline_branches: None,
                constructor_details: None,
            };
        }
        let source = serde_json::json!({
            "constructor": if context.is_some() { "shared_context" } else { "bare_device" },
            "adapter": context.map(|c| format!("{:?}", c.adapter().get_info())),
            "format":format!("{format:?}"), "output_sample_count":samples,
            "cpu_profile_supplied":cpu_profile_supplied, "config_debug":format!("{config:?}"),
        });
        Self {
            started: Some(Instant::now()),
            source,
            samples: Vec::with_capacity(7),
            pipeline_samples: None,
            pipeline_branches: None,
            constructor_details: None,
        }
    }

    pub(in crate::canvas_wgpu) fn enabled(&self) -> bool {
        self.started.is_some()
    }

    pub(in crate::canvas_wgpu) fn start(&self) -> Option<Instant> {
        self.started.map(|_| Instant::now())
    }

    pub(in crate::canvas_wgpu) fn record(&mut self, phase: &'static str, start: Option<Instant>) {
        if let Some(start) = start {
            self.samples.push(Sample {
                phase,
                wall_ms: start.elapsed().as_secs_f64() * 1000.0,
            });
        }
    }

    pub(in crate::canvas_wgpu) fn measure<T>(
        &mut self,
        phase: &'static str,
        create: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let start = self.start();
        let candidate = create(self);
        self.record(phase, start);
        candidate
    }

    /// 借同一构造探针记录互斥来源叶；None/关闭时不取时间、不分配或改写返回值。
    /// 工厂包含原descriptor装配，ShaderModule API墙钟也不等于纯驱动编译或GPU完成。
    pub(in crate::canvas_wgpu) fn pipeline<T>(
        timing: Option<&mut Self>,
        kind: &'static str,
        name: &'static str,
        create: impl FnOnce() -> T,
    ) -> T {
        let start = timing.as_ref().and_then(|probe| probe.start());
        let candidate = create();
        let wall_ms = start.map(|start| start.elapsed().as_secs_f64() * 1000.0);
        if let (Some(probe), Some(wall_ms)) = (timing, wall_ms) {
            probe
                .pipeline_samples
                .get_or_insert_with(|| Vec::with_capacity(32))
                .push(PipelineSample {
                    kind,
                    name,
                    wall_ms,
                });
        }
        candidate
    }

    /// 在同一探针内记录原构造工厂；父阶段与owner均是原实际调用范围。
    pub(in crate::canvas_wgpu) fn factory<T>(
        timing: Option<&mut Self>,
        parent: &'static str,
        owner: &'static str,
        kind: &'static str,
        name: &'static str,
        create: impl FnOnce() -> T,
    ) -> T {
        let start = timing.as_ref().and_then(|probe| probe.start());
        let candidate = create();
        if let Some(probe) = timing {
            probe.factory_record(parent, owner, kind, name, start);
        }
        candidate
    }

    /// 同线程原scope的起止也归本owner；等待是CPU wall，不能当GPU完成。
    pub(in crate::canvas_wgpu) fn factory_record(
        &mut self,
        parent: &'static str,
        owner: &'static str,
        kind: &'static str,
        name: &'static str,
        start: Option<Instant>,
    ) {
        if let Some(start) = start {
            let wall_ms = start.elapsed().as_secs_f64() * 1000.0;
            self.constructor_details
                .get_or_insert_default()
                .samples
                .push(FactorySample {
                    parent,
                    owner,
                    kind,
                    name,
                    wall_ms,
                });
        }
    }

    /// 保存已经由原设备/配置选择的实际分支，未执行工厂不补零样本。
    pub(in crate::canvas_wgpu) fn factory_branch(
        timing: Option<&mut Self>,
        name: &'static str,
        enabled: bool,
    ) {
        let Some(probe) = timing else { return };
        if probe.started.is_some() {
            probe
                .constructor_details
                .get_or_insert_default()
                .branches
                .push(Branch { name, enabled });
        }
    }

    /// 只投影原工厂已经选择/创建的实际分支，不能从采样项缺失反推某能力未执行。
    pub(in crate::canvas_wgpu) fn pipeline_branches(
        timing: Option<&mut Self>,
        legacy: bool,
        visible: bool,
        shadow_cascades: bool,
    ) {
        let Some(probe) = timing else { return };
        if probe.started.is_some() {
            probe.pipeline_branches = Some(PipelineBranches {
                legacy,
                visible,
                visible_surface_deferred: visible,
                direct_surface_deferred: true,
                shadow_cascades,
            });
        }
    }

    pub(in crate::canvas_wgpu) fn finish(self, success: bool) {
        if let Some(record) = self.report(success) {
            eprintln!("{record}");
        }
    }

    fn report(self, success: bool) -> Option<serde_json::Value> {
        let started = self.started?;
        let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
        // 原七阶段/schema保持；二级互斥叶只包含在scene_pipelines内，不能与父量重复相加。
        let mut record = serde_json::json!({
            "schema":"xor-renderer-initialization/1", "domain":"CanvasRendererInit",
            "success":success, "source":self.source, "phases":self.samples,
            "checked_total_wall_ms":wall_ms, "scope":"cpu_wall_only_no_gpu_completion",
        });
        if let Some(samples) = self.pipeline_samples {
            record["pipeline_breakdown"] = serde_json::json!({
                "schema":"xor-scene-pipeline-stages/3", "samples":samples,
                "branches":self.pipeline_branches,
                "scope":"disjoint_cpu_call_leaves_in_scene_pipelines_no_gpu_completion",
            });
        }
        if let Some(details) = self.constructor_details {
            record["constructor_breakdown"] = details.report();
        }
        Some(record)
    }
}

#[cfg(test)]
mod tests;
