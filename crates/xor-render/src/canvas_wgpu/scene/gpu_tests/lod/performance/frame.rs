//! render CPU时钟只包公开调用；实际提交/等待、查询回读、图像读取均另列。
use super::*;
use std::{sync::mpsc, time::Duration};

pub(super) struct Output {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Output {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = target::texture(device, FORMAT, model::EXTENT);
        let view = texture.create_view(&Default::default());
        Self { texture, view }
    }

    pub fn draw(
        &self,
        renderer: &mut WgpuCanvasRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        capture: bool,
    ) -> Result<(model::Frame, Option<target::Capture>), String> {
        let requests = [target::request(model::EXTENT)];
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
                    width: model::EXTENT[0],
                    height: model::EXTENT[1],
                    sample_count: 1,
                },
                &requests,
            )
            .map_err(|error| error.to_string())?;
        let render_cpu_ns = started.elapsed().as_nanos();
        // clone诊断与独立HDR读取PSO不计入生产render CPU，也在生产query末端之后。
        let diagnostics = renderer.diagnostics().clone();
        let lod_active_views = renderer.scene.lod_active_views;
        let hdr = capture.then(|| {
            probe::draw(
                device,
                &mut encoder,
                &renderer.scene.targets.as_ref().unwrap().hdr,
                model::EXTENT,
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
        let image = hdr.map(|hdr| target::Capture {
            output: target::read(&self.texture, 4, device, queue),
            hdr: target::read(&hdr, 8, device, queue),
        });
        Ok((
            model::Frame {
                diagnostics,
                render_cpu_ns,
                submit_poll_cpu_ns,
                completed_callback,
                lod_active_views,
                gpu_samples,
                coverage,
                upload_gpu_samples,
                upload_coverage,
            },
            image,
        ))
    }
}
