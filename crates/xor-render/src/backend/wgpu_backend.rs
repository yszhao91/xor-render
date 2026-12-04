use crate::RenderDevice;
use xor_base::{XorError, XorResult};

/// 中文说明：仅请求适配器明确支持的可选设备特性。
fn requested_device_features(adapter_features: wgpu::Features) -> wgpu::Features {
    let timestamp_features =
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if adapter_features.contains(timestamp_features) {
        timestamp_features
    } else {
        wgpu::Features::empty()
    }
}

/// 中文说明：基于 wgpu 的渲染设备实现。
pub struct WgpuRenderDevice {
    instance: wgpu::Instance,
    adapter: Option<wgpu::Adapter>,
    device: Option<wgpu::Device>,
    queue: Option<wgpu::Queue>,
    surface: Option<wgpu::Surface<'static>>,
    surface_config: Option<wgpu::SurfaceConfiguration>,
    window: Option<std::sync::Arc<winit::window::Window>>,
    current_texture: Option<wgpu::SurfaceTexture>,
    current_view: Option<wgpu::TextureView>,
}

impl WgpuRenderDevice {
    /// 中文说明：创建新的 wgpu 渲染设备。
    pub fn new() -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            flags: wgpu::InstanceFlags::default(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: wgpu::BackendOptions::default(),
            display: None,
        });

        Self {
            instance,
            adapter: None,
            device: None,
            queue: None,
            surface: None,
            surface_config: None,
            window: None,
            current_texture: None,
            current_view: None,
        }
    }

    /// 中文说明：使用窗口初始化渲染设备。
    pub fn with_window(&mut self, window: std::sync::Arc<winit::window::Window>) -> XorResult<()> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            pollster::block_on(self.with_window_async(window))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = window;
            Err(XorError::message(
                "WebGPU 必须使用 with_window_async，不能同步阻塞浏览器",
            ))
        }
    }

    /// 同一设备和窗口初始化的异步入口；浏览器不使用线程阻塞等待。
    pub async fn with_window_async(
        &mut self,
        window: std::sync::Arc<winit::window::Window>,
    ) -> XorResult<()> {
        // 创建 surface
        let surface = self
            .instance
            .create_surface(window.clone())
            .map_err(|e| XorError::message(format!("Failed to create surface: {}", e)))?;

        // 请求 adapter
        let adapter = self
            .instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .map_err(|e| XorError::message(format!("Failed to find suitable adapter: {}", e)))?;

        // 请求 device 和 queue
        let required_features = requested_device_features(adapter.features());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Xor Render Device"),
                required_features,
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
                experimental_features: wgpu::ExperimentalFeatures::default(),
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| XorError::message(format!("Failed to create device: {}", e)))?;

        // 配置 surface
        let size = window.inner_size();
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        surface.configure(&device, &config);

        self.adapter = Some(adapter);
        self.device = Some(device);
        self.queue = Some(queue);
        self.surface = Some(surface);
        self.surface_config = Some(config);
        self.window = Some(window);

        Ok(())
    }

    /// 中文说明：获取 wgpu device 引用。
    pub fn device(&self) -> Option<&wgpu::Device> {
        self.device.as_ref()
    }

    /// 中文说明：获取 wgpu queue 引用。
    pub fn queue(&self) -> Option<&wgpu::Queue> {
        self.queue.as_ref()
    }

    /// 中文说明：获取 surface 引用。
    pub fn surface(&self) -> Option<&wgpu::Surface<'_>> {
        self.surface.as_ref()
    }

    /// 中文说明：调整 surface 大小。
    pub fn resize(&mut self, width: u32, height: u32) -> XorResult<()> {
        if let (Some(config), Some(surface), Some(device)) = (
            self.surface_config.as_mut(),
            self.surface.as_ref(),
            self.device.as_ref(),
        ) {
            config.width = width.max(1);
            config.height = height.max(1);
            surface.configure(device, config);
        }
        Ok(())
    }

    /// 中文说明：获取当前帧的 texture view。
    pub fn current_view(&self) -> Option<&wgpu::TextureView> {
        self.current_view.as_ref()
    }

    /// 中文说明：创建命令编码器。
    pub fn create_command_encoder(&self) -> Option<wgpu::CommandEncoder> {
        self.device.as_ref().map(|device| {
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Xor Command Encoder"),
            })
        })
    }

    /// 中文说明：提交命令缓冲区。
    pub fn submit_commands(&self, commands: Vec<wgpu::CommandBuffer>) {
        if let Some(queue) = self.queue.as_ref() {
            queue.submit(commands);
        }
    }

    /// 中文说明：获取 surface 配置。
    pub fn surface_config(&self) -> Option<&wgpu::SurfaceConfiguration> {
        self.surface_config.as_ref()
    }

    /// 中文说明：获取 adapter 信息。
    pub fn adapter_info(&self) -> Option<wgpu::AdapterInfo> {
        self.adapter.as_ref().map(|adapter| adapter.get_info())
    }
}

impl Default for WgpuRenderDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderDevice for WgpuRenderDevice {
    fn initialize(&mut self) -> XorResult<()> {
        if self.device.is_none() {
            return Err(XorError::message(
                "Device not initialized. Call with_window first.",
            ));
        }
        Ok(())
    }

    fn begin_frame(&mut self) -> XorResult<()> {
        // 中文说明：开始新的渲染帧，获取 surface texture。
        let surface = self
            .surface
            .as_ref()
            .ok_or_else(|| XorError::message("Surface not initialized"))?;

        let output = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Timeout => {
                return Err(XorError::message("Surface texture acquisition timeout"));
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                return Err(XorError::message("Surface texture outdated"));
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(XorError::message("Surface texture lost"));
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                return Err(XorError::message("Surface texture occluded"));
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(XorError::message("Surface texture validation failed"));
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.current_texture = Some(output);
        self.current_view = Some(view);

        Ok(())
    }

    fn end_frame(&mut self) -> XorResult<()> {
        // 中文说明：结束渲染帧，提交命令并呈现。
        if let Some(texture) = self.current_texture.take() {
            texture.present();
        }
        self.current_view = None;

        Ok(())
    }

    fn name(&self) -> &str {
        "wgpu"
    }
}

#[cfg(test)]
mod tests;
