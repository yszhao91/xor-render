//! 只计生产render编码；读图/测试PSO/等待在测量段外，查询按真实帧身份配对。
use super::*;
use crate::production::{GpuFrameTiming, GpuTimingCoverage, ProductionFrameDiagnostics};
use std::sync::mpsc;
use web_time::{Duration, Instant};

mod sample;
pub(super) use sample::{sample, Sample};

#[derive(serde::Serialize)]
pub(super) struct Frame {
    pub diagnostics: ProductionFrameDiagnostics,
    pub render_cpu_ns: u128,
    pub submit_poll_cpu_ns: u128,
    pub completed_callback: bool,
    pub gpu_samples: Vec<GpuFrameTiming>,
    pub coverage: GpuTimingCoverage,
    pub upload_gpu_samples: Vec<GpuFrameTiming>,
    pub upload_coverage: GpuTimingCoverage,
}

pub(super) struct Output {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Output {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = support::frame::texture(device, FORMAT, [256, 256]);
        let view = texture.create_view(&Default::default());
        Self { texture, view }
    }

    pub fn frame(
        &self,
        renderer: &mut WgpuCanvasRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        capture: Option<&str>,
    ) -> Result<Frame, String> {
        let mut encoder = device.create_command_encoder(&Default::default());
        let started = Instant::now();
        renderer
            .render(
                WgpuCanvasTarget {
                    device,
                    queue,
                    encoder: &mut encoder,
                    color_view: &self.view,
                    resolve_target: None,
                    format: FORMAT,
                    width: 256,
                    height: 256,
                    sample_count: 1,
                },
                &[support::frame::request([256, 256])],
            )
            .map_err(|error| error.to_string())?;
        let render_cpu_ns = started.elapsed().as_nanos();
        let diagnostics = renderer.diagnostics().clone();
        // 仪表的实际HDR副本编码不计入生产render CPU，且在生产timer结束之后。
        let hdr = capture.map(|_| {
            let targets = renderer.scene.targets.as_ref().unwrap();
            crate::canvas_wgpu::scene::gpu_tests::target_budget::probe::draw(
                device,
                &mut encoder,
                &targets.hdr,
                [256, 256],
                false,
            )
        });
        let started = Instant::now();
        queue.submit([encoder.finish()]);
        let (tx, rx) = mpsc::channel();
        queue.on_submitted_work_done(move || {
            let _ = tx.send(());
        });
        let poll = device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        });
        let completed_callback = poll.is_ok() && rx.recv_timeout(Duration::from_secs(5)).is_ok();
        let submit_poll_cpu_ns = started.elapsed().as_nanos();
        renderer.scene.gpu_timer.test_collect_completed(device);
        let gpu_samples = renderer.scene.gpu_timer.take_samples();
        let coverage = renderer.scene.gpu_timer.coverage();
        renderer
            .scene
            .upload_gpu_timer
            .test_collect_completed(device);
        let upload_gpu_samples = renderer.scene.upload_gpu_timer.take_samples();
        let upload_coverage = renderer.scene.upload_gpu_timer.coverage();
        if let (Some(label), Some(hdr)) = (capture, hdr) {
            super::super::super::image::save(
                label,
                "rgba16f",
                &support::frame::read(&hdr, 8, device, queue),
            );
            super::super::super::image::save(
                label,
                "rgba",
                &support::frame::read(&self.texture, 4, device, queue),
            );
        }
        Ok(Frame {
            diagnostics,
            render_cpu_ns,
            submit_poll_cpu_ns,
            completed_callback,
            gpu_samples,
            coverage,
            upload_gpu_samples,
            upload_coverage,
        })
    }
}
