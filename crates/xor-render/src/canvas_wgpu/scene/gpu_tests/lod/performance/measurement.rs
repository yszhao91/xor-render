//! 完整公开构造/安装和逐帧编码，真实GPU回读与保存发生在所有render时钟之外。
use super::*;

pub(super) fn renderer(
    fixture: &fixture::Fixture,
    scene: &CanvasSceneSnapshot,
    device: &wgpu::Device,
    lod: bool,
) -> (WgpuCanvasRenderer, u128, u128) {
    let started = Instant::now();
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, fixture::config(lod));
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    let constructor = started.elapsed().as_nanos();
    let started = Instant::now();
    renderer.set_assets(&fixture.assets);
    renderer.set_scene(scene);
    let input = started.elapsed().as_nanos();
    (renderer, constructor, input)
}

pub(super) struct Measurement<'a> {
    pub fixture: &'a fixture::Fixture,
    pub output: &'a frame::Output,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub timestamps: bool,
}

impl Measurement<'_> {
    fn observe(
        &self,
        renderer: &mut WgpuCanvasRenderer,
        lod: bool,
        stable: bool,
        phase: &str,
        failures: &mut Vec<String>,
    ) -> model::Observation {
        match self.output.draw(renderer, self.device, self.queue, false) {
            Ok((frame, _)) => {
                failures.extend(
                    contracts::check(
                        &frame,
                        lod,
                        self.timestamps,
                        self.fixture.case.sources,
                        stable,
                    )
                    .into_iter()
                    .map(|f| format!("{phase}: {f}")),
                );
                model::Observation {
                    frame: Some(frame),
                    error: None,
                }
            }
            Err(error) => {
                failures.push(format!("{phase}: render Err={error}"));
                model::Observation {
                    frame: None,
                    error: Some(error),
                }
            }
        }
    }

    pub fn sample(&self, block: usize, slot: usize, lod: bool) -> model::Sample {
        let Self {
            fixture,
            output: _,
            device,
            queue,
            timestamps,
        } = *self;
        let label = format!(
            "e43-lod-{}-block{block:02}-slot{slot}-on{lod}",
            fixture.case.label
        );
        let (mut renderer, constructor_cpu_ns, input_cpu_ns) =
            renderer(fixture, &fixture.scene, device, lod);
        let mut failures = Vec::new();
        let cold = self.observe(&mut renderer, lod, false, "cold", &mut failures);
        let warmup = (0..model::WARMUP)
            .map(|i| {
                self.observe(
                    &mut renderer,
                    lod,
                    false,
                    &format!("warmup{i}"),
                    &mut failures,
                )
            })
            .collect();
        let stable: Vec<_> = (0..model::STABLE)
            .map(|i| {
                self.observe(
                    &mut renderer,
                    lod,
                    true,
                    &format!("stable{i}"),
                    &mut failures,
                )
            })
            .collect();
        let geometry = if stable.last().is_some_and(|f| f.frame.is_some()) {
            match geometry::capture(&renderer, device, queue, lod, &label) {
                Ok(facts) => {
                    failures.extend(geometry::check(&facts, fixture.case, lod));
                    Some(facts)
                }
                Err(error) => {
                    failures.push(format!("actual geometry: {error}"));
                    None
                }
            }
        } else {
            None
        };
        let all = std::iter::once(&cold).chain(&warmup).chain(&stable);
        let indices: Vec<_> = all
            .filter_map(|f| f.frame.as_ref().map(|f| f.diagnostics.frame_index))
            .collect();
        if indices.len() != 1 + model::WARMUP + model::STABLE
            || indices.windows(2).any(|p| p[0] >= p[1])
        {
            failures.push("冷/预热/稳态原索引缺失或不单调".into());
        }
        model::Sample {
            label,
            case: fixture.case,
            block,
            slot,
            lod_enabled: lod,
            timestamps_requested: timestamps,
            fixture_identity: fixture.identity.clone(),
            constructor_cpu_ns,
            input_cpu_ns,
            cold,
            warmup,
            stable,
            geometry,
            failures,
        }
    }
}
