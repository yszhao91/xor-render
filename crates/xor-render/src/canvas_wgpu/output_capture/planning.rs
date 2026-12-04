use super::{
    layout::{zeroed, CaptureLayout},
    owner::{CaptureOwner, EncodedState},
    CanvasCaptureError as Error, CanvasCaptureRequest, CanvasFrameCapture,
};
use crate::canvas_wgpu::{resource_budget::ResourceBudgetError, WgpuCanvasRenderer};
use std::sync::{atomic::AtomicU64, Arc, Mutex};
impl WgpuCanvasRenderer {
    /// 冷请求一次准入；GPU读回/CPU数据/EXR行工作与离屏SDR都收费到原target账本。
    /// 限额拒绝发生在创建GPU资源之前；不改变原renderer场景或文件。
    pub fn plan_output_capture(
        &self,
        context: &Arc<xor_gpu::GpuContext>,
        request: CanvasCaptureRequest,
    ) -> Result<CanvasFrameCapture, Error> {
        if !self
            .gpu_context
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(c, context))
        {
            return Err(Error::ContextMismatch);
        }
        if self.format != wgpu::TextureFormat::Rgba8UnormSrgb || self.sample_count != 1 {
            return Err(Error::Invalid(
                "离屏SDR目标需要Rgba8UnormSrgb单采样，场景MSAA独立",
            ));
        }
        context
            .ensure_available()
            .map_err(|e| Error::Readback(e.to_string()))?;
        let mut layout = CaptureLayout::new(&context.device().limits(), &request)?;
        let budget = self.scene.capture_resource_budget();
        let mut reservation = budget.reserve(layout.total_bytes).map_err(map_budget)?;
        let pixels = zeroed(layout.cpu_bytes)?;
        let work = zeroed(layout.work_bytes)?;
        let extra = pixels
            .capacity()
            .checked_sub(layout.cpu_bytes)
            .and_then(|v| {
                work.capacity()
                    .checked_sub(layout.work_bytes)
                    .and_then(|w| v.checked_add(w))
            })
            .ok_or(Error::ArithmeticOverflow)? as u64;
        let capacity_lease = if extra == 0 {
            None
        } else {
            let mut extra_plan = budget.reserve(extra).map_err(map_budget)?;
            Some(extra_plan.lease(extra).map_err(map_budget)?)
        };
        // Vec实现允许实际capacity超过请求；额外逻辑容量须在GPU创建前共同收费。
        let gpu_lease = reservation.lease(layout.gpu_bytes).map_err(map_budget)?;
        let cpu_lease = reservation
            .lease(layout.total_bytes - layout.gpu_bytes - layout.sdr_bytes)
            .map_err(map_budget)?;
        let output_lease = reservation.lease(layout.sdr_bytes).map_err(map_budget)?;
        layout.total_bytes = layout
            .total_bytes
            .checked_add(extra)
            .ok_or(Error::ArithmeticOverflow)?;
        let device = context.device();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor paid professional output readback"),
            size: layout.gpu_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Xor paid professional output SDR"),
            size: wgpu::Extent3d {
                width: request.target_extent[0],
                height: request.target_extent[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = output.create_view(&Default::default());
        Ok(CanvasFrameCapture {
            owner: Arc::new(CaptureOwner {
                context: context.clone(),
                buffer,
                output,
                view,
                gpu_lease,
                _cpu_lease: cpu_lease,
                _capacity_lease: capacity_lease,
                output_lease,
                submitted: AtomicU64::new(0),
                encoded: Mutex::new(EncodedState::default()),
            }),
            request,
            layout,
            pixels,
            work,
            registered: false,
            source_graph: None,
        })
    }
}
fn map_budget(error: ResourceBudgetError) -> Error {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => Error::Capacity {
            required_bytes,
            limit_bytes,
        },
        _ => Error::ArithmeticOverflow,
    }
}
