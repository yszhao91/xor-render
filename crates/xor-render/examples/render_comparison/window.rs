//! 原生窗口生命周期；帧只提交一次，显式原Owner上传背压重试，不逐帧等待GPU。
use super::{
    arguments::Arguments,
    fixture::{self, Fixture},
    frame_statistics::distribution,
    presentation::Presentation,
    report::Sample,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Instant,
};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};
use xor_render::canvas_wgpu::{CanvasRenderError, WgpuCanvasAttachments, WgpuCanvasRenderer};

struct Active {
    window: Arc<Window>,
    presentation: Presentation,
    renderer: WgpuCanvasRenderer,
    ready: Option<Instant>,
    previous: Option<Instant>,
    measured: Option<Instant>,
    samples: Vec<Sample>,
    gpu: BTreeMap<u64, xor_render::production::GpuFrameTiming>,
    backpressure: u64,
}
struct App {
    args: Arguments,
    fixture: Fixture,
    active: Option<Active>,
    error: Option<String>,
    errors: Arc<Mutex<Vec<String>>>,
}
pub(crate) fn run(fixture: Fixture, args: Arguments) -> Result<(), String> {
    std::fs::create_dir_all(&args.output).map_err(|e| e.to_string())?;
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        args,
        fixture,
        active: None,
        error: None,
        errors: Default::default(),
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(error) = app.error {
        return Err(error);
    }
    Ok(())
}
impl App {
    fn initialize(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title(format!("Xor comparison: {}", self.args.case))
                        .with_inner_size(PhysicalSize::new(self.args.width, self.args.height))
                        .with_position(PhysicalPosition::new(24, 24))
                        .with_resizable(false),
                )
                .map_err(|e| e.to_string())?,
        );
        if window.inner_size() != PhysicalSize::new(self.args.width, self.args.height) {
            return Err("实际客户区与测试附件不一致".into());
        }
        let presentation = Presentation::new(window.clone(), &self.args)?;
        let errors = self.errors.clone();
        presentation
            .context
            .device()
            .on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
                eprintln!("未预期GPU错误：{error}");
                errors.lock().unwrap().push(error.to_string());
            }));
        let mut renderer = pollster::block_on(WgpuCanvasRenderer::try_with_context_async(
            &presentation.context,
            presentation.format,
            1,
            fixture::quality(&self.args.case),
        ))
        .map_err(|e| e.to_string())?;
        renderer.set_display_style(xor_render::canvas_scene::CanvasDisplayStyle::Shaded);
        renderer.set_assets(&self.fixture.assets);
        renderer.replace_scene(self.fixture.scene.clone());
        eprintln!(
            "XOR_WINDOW_READY {:?} extent={}x{} present={:?} pid={}",
            presentation.context.adapter().get_info(),
            self.args.width,
            self.args.height,
            presentation.config.present_mode,
            std::process::id()
        );
        self.active = Some(Active {
            window,
            presentation,
            renderer,
            ready: None,
            previous: None,
            measured: None,
            samples: Vec::new(),
            gpu: BTreeMap::new(),
            backpressure: 0,
        });
        Ok(())
    }
    fn draw(&mut self) -> Result<bool, String> {
        let active = self.active.as_mut().ok_or("窗口未就绪")?;
        let start = Instant::now();
        let interval = active
            .previous
            .map(|t| start.duration_since(t).as_secs_f64() * 1000.);
        active.previous = Some(start);
        let acquire = Instant::now();
        let output = match active.presentation.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(output) => output,
            other => return Err(format!("原生Surface未取得稳定帧：{other:?}")),
        };
        let acquire_ms = acquire.elapsed().as_secs_f64() * 1000.;
        let target = output.texture.create_view(&Default::default());
        let encode = Instant::now();
        let mut frame = loop {
            let mut frame = active
                .presentation
                .context
                .create_frame_encoder(Some("同平台窗口对照"));
            let result = pollster::block_on(active.renderer.render_frame_async(
                &mut frame,
                WgpuCanvasAttachments {
                    color_view: &active.presentation.color,
                    resolve_target: None,
                    format: active.presentation.format,
                    width: self.args.width,
                    height: self.args.height,
                    sample_count: 1,
                },
                std::slice::from_ref(&self.fixture.request),
            ));
            match result {
                Ok(()) => break frame,
                Err(CanvasRenderError::UploadFrameLimitExceeded { .. }) => {
                    drop(frame);
                    active.backpressure += 1;
                    active.presentation.drain()?;
                }
                Err(error) => return Err(error.to_string()),
            }
        };
        active
            .presentation
            .blit
            .encode(&mut frame, &active.presentation.color, &target);
        let encode_ms = encode.elapsed().as_secs_f64() * 1000.;
        let submit = Instant::now();
        active
            .presentation
            .context
            .submit_frame(frame.finish())
            .map_err(|e| e.to_string())?;
        let submit_ms = submit.elapsed().as_secs_f64() * 1000.;
        let present = Instant::now();
        output.present();
        let present_api_ms = present.elapsed().as_secs_f64() * 1000.;
        active
            .presentation
            .context
            .device()
            .poll(wgpu::PollType::Poll)
            .map_err(|e| e.to_string())?;
        let errors = self.errors.lock().unwrap();
        if !errors.is_empty() {
            return Err(format!("GPU错误{errors:?}"));
        }
        drop(errors);
        let diagnostics = active.renderer.diagnostics();
        for sample in &diagnostics.gpu_samples {
            active.gpu.insert(sample.frame_index, sample.clone());
        }
        let ready = *active.ready.get_or_insert_with(Instant::now);
        if ready.elapsed().as_secs_f64() >= self.args.warmup_seconds {
            if diagnostics.scene_programs.frame_created_pipelines != 0
                || diagnostics.uploaded_vertex_bytes != 0
                || diagnostics.uploaded_index_bytes != 0
            {
                return Err("稳定窗口仍编译PSO或上传几何".into());
            }
            let measured = *active.measured.get_or_insert(start);
            active.samples.push(Sample {
                index: diagnostics.frame_index,
                since_start_ms: start.duration_since(measured).as_secs_f64() * 1000.,
                interval_ms: interval.ok_or("缺前帧")?,
                acquire_ms,
                encode_ms,
                submit_ms,
                present_api_ms,
            });
            if measured.elapsed().as_secs_f64() >= self.args.seconds {
                return Ok(true);
            }
            if active.samples.len() >= 100000 {
                return Err("窗口样本超过10万预算".into());
            }
        }
        Ok(false)
    }
    fn finish(&mut self) -> Result<(), String> {
        let active = self.active.as_mut().ok_or("缺完成窗口")?;
        active.presentation.drain()?;
        let info = active.presentation.context.adapter().get_info();
        let data = serde_json::json!({"schema":"xor-comparison-window/1","case":self.args.case,
            "adapter":{"name":info.name,"backend":format!("{:?}",info.backend),"vendor":info.vendor,"device":info.device,"driver":info.driver},
            "width":self.args.width,"height":self.args.height,"scale_factor":active.window.scale_factor(),
            "actual_client_size":[active.window.inner_size().width,active.window.inner_size().height],
            "present_mode":format!("{:?}",active.presentation.config.present_mode),"warmup_seconds":self.args.warmup_seconds,
            "interval_ms":distribution(active.samples.iter().map(|s|s.interval_ms).collect()),
            "encode_ms":distribution(active.samples.iter().map(|s|s.encode_ms).collect()),"backpressure":active.backpressure,
            "samples":active.samples,"gpu_completed_samples":active.gpu.values().collect::<Vec<_>>(),
            "last_diagnostics":active.renderer.diagnostics(),"scope":"真实Surface窗口主机间隔；实际显示/丢帧以同轮PresentMon为准；GPU查询异步尾部尚未消费不伪装全覆盖"});
        std::fs::write(
            self.args.output.join("report.json"),
            serde_json::to_vec_pretty(&data).unwrap(),
        )
        .map_err(|e| e.to_string())
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.active.is_some() {
            return;
        }
        if let Err(error) = self.initialize(event_loop) {
            self.error = Some(error);
            event_loop.exit();
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let result = match event {
            WindowEvent::CloseRequested => Err("窗口提前关闭，拒绝截短成绩".into()),
            WindowEvent::RedrawRequested => self.draw().and_then(|done| {
                if done {
                    self.finish()?;
                    event_loop.exit();
                }
                Ok(())
            }),
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.error = Some(error);
            event_loop.exit();
        }
    }
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(active) = &self.active {
            active.window.request_redraw();
        }
    }
}
