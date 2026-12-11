//! 真实Windows窗口Surface，指定DX12/硬件与呈现模式；禁止静默降级或离屏替代。
use super::arguments::Arguments;
use std::sync::Arc;
use winit::window::Window;
use xor_gpu::{GpuContext, GpuInstance};
pub(crate) struct Presentation {
    pub context: Arc<GpuContext>,
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub color: wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    pub blit: xor_gpu::GpuTextureBlit,
}
impl Presentation {
    /// 原生宿主只在已确认背压及测量结束时有界排空；稳定热帧保持非阻塞Poll。
    pub(crate) fn drain(&self) -> Result<(), String> {
        self.context
            .device()
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(15)),
            })
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    pub(crate) fn new(window: Arc<Window>, args: &Arguments) -> Result<Self, String> {
        let instance = GpuInstance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .instance()
            .create_surface(window)
            .map_err(|e| e.to_string())?;
        let context = pollster::block_on(GpuContext::request_owned(
            instance,
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            },
            |adapter| {
                let limits = adapter.limits();
                wgpu::DeviceDescriptor {
                    required_features: wgpu::Features::TIMESTAMP_QUERY
                        | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
                    required_limits: wgpu::Limits {
                        max_sampled_textures_per_shader_stage: limits
                            .max_sampled_textures_per_shader_stage
                            .min(32),
                        max_samplers_per_shader_stage: limits.max_samplers_per_shader_stage.min(18),
                        max_uniform_buffers_per_shader_stage: limits
                            .max_uniform_buffers_per_shader_stage
                            .min(12),
                        max_dynamic_uniform_buffers_per_pipeline_layout: limits
                            .max_dynamic_uniform_buffers_per_pipeline_layout
                            .min(5),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            },
        ))
        .map_err(|e| e.to_string())?;
        if context.adapter().get_info().device_type == wgpu::DeviceType::Cpu {
            return Err("拒绝软件设备".into());
        }
        let caps = surface.get_capabilities(context.adapter());
        let present_mode = if args.present == "immediate" {
            wgpu::PresentMode::Immediate
        } else {
            wgpu::PresentMode::Fifo
        };
        if !caps.present_modes.contains(&present_mode) {
            return Err("设备不支持指定present模式".into());
        }
        let format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .ok_or("缺sRGB Surface格式")?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: args.width,
            height: args.height,
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(context.device(), &config);
        let source = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("同Web持久中间目标"),
            size: wgpu::Extent3d {
                width: args.width,
                height: args.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let color = source.create_view(&Default::default());
        let blit = xor_gpu::GpuTextureBlit::new(context.device(), format);
        Ok(Self {
            context,
            surface,
            config,
            color,
            format,
            blit,
        })
    }
}
