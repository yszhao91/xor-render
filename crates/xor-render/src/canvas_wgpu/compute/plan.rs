pub(super) mod readback;
pub(super) mod resources;
use super::{
    frame_graph,
    owner::{ComputeReadbackBuffer, ComputeReadbackTexture, ExecutionOwner, ReadbackData},
    request, ComputeDispatchRequest, ComputeError as Error, ComputeExecutionPlan,
    PreparedComputeProgram,
};
use crate::canvas_wgpu::{scene::checked_program_creation_async, WgpuCanvasRenderer};
use std::sync::{atomic::AtomicU64, Arc};

impl WgpuCanvasRenderer {
    /// 独立资源事务：全部票据、CPU读回容量、图资格先成功，再创建Buffer/BG。
    pub fn plan_compute(
        &self,
        program: &PreparedComputeProgram,
        r: &ComputeDispatchRequest,
    ) -> Result<ComputeExecutionPlan, Error> {
        crate::canvas_wgpu::async_support::wait_native(self.plan_compute_async(program, r))
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn plan_compute_async(
        &self,
        program: &PreparedComputeProgram,
        r: &ComputeDispatchRequest,
    ) -> Result<ComputeExecutionPlan, Error> {
        let context = self.gpu_context.as_ref().ok_or(Error::ContextMismatch)?;
        if !Arc::ptr_eq(context, &program.owner.context) {
            return Err(Error::ContextMismatch);
        }
        if !self.scene.owns_compute_program(&program.owner._capacity) {
            return Err(Error::Invalid("Prepared程序不属本Renderer计数账本".into()));
        }
        context
            .ensure_available()
            .map_err(|e| Error::DeviceLost(e.to_string()))?;
        let device = context.device();
        let images = super::images::ImageShapes::new(r, context)?;
        super::layout::recheck(
            &program.owner.bindings,
            &program.owner.sampling_pairs,
            r,
            &images,
        )?;
        let shape = request::shape(
            &program.owner.bindings,
            program.owner.workgroup,
            r,
            &device.limits(),
            images,
        )?;
        if shape.no_work {
            return Ok(ComputeExecutionPlan {
                owner: None,
                data: Vec::new(),
                outputs: Vec::new(),
                texture_outputs: Vec::new(),
            });
        }
        let mut gpu = self
            .scene
            .compute_resource_budget()
            .reserve(shape.buffer_bytes)?;
        let readback::ReadbackPlan {
            data,
            outputs,
            texture_outputs,
            staging_lease,
            cpu_lease,
            extra_cpu_lease,
        } = readback::reserve(&self.scene.capture_resource_budget(), &shape)?;
        let mut leases = Vec::new();
        let mut plans = Vec::new();
        leases
            .try_reserve_exact(shape.buffers.len())
            .map_err(|_| Error::Invalid("buffer票据目录分配失败".into()))?;
        plans
            .try_reserve_exact(shape.buffers.len())
            .map_err(|_| Error::Invalid("上传票据目录分配失败".into()))?;
        for buffer in &shape.buffers {
            leases.push(gpu.lease(buffer.physical)?);
            plans.push(self.upload_pool.plan_deferred(buffer.physical)?);
        }
        let image_plans = super::images::ImageReservations::reserve(self, &shape.images)?;
        // 图先核真实费用与Owner域；不从作者slot伪造GPU身份。
        let graph = frame_graph::compile(
            &program.owner,
            &shape,
            &leases,
            &plans,
            &image_plans,
            staging_lease.as_ref(),
        )?;
        let created = checked_program_creation_async(device, "author Compute resources", || {
            resources::create(
                self,
                program,
                &shape,
                r,
                resources::Plans {
                    leases,
                    uploads: plans,
                    images: image_plans,
                    staging: staging_lease.as_ref(),
                },
            )
        })
        .await?;
        context
            .ensure_available()
            .map_err(crate::canvas_wgpu::CanvasRenderError::GpuDeviceLost)?;
        Ok(ComputeExecutionPlan {
            owner: Some(Arc::new(ExecutionOwner {
                program: program.owner.clone(),
                buffers: created.buffers,
                bindings: created.bindings,
                uploads: created.uploads,
                images: created.images,
                image_reads: shape.image_reads,
                workgroups: r.workgroups,
                staging: created.staging,
                _staging_lease: staging_lease,
                _cpu_lease: cpu_lease,
                _extra_cpu_lease: extra_cpu_lease,
                reads: shape.reads,
                graph,
                submitted: AtomicU64::new(0),
            })),
            data,
            outputs,
            texture_outputs,
        })
    }
}
