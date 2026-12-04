pub(super) mod source;
use super::{
    layout, owner::ProgramOwner, ComputeError as Error, ComputeProgramRequest,
    PreparedComputeProgram,
};
use crate::canvas_wgpu::WgpuCanvasRenderer;
use std::sync::Arc;
use web_time::Instant;
use xor_xsl::shader_module::{ShaderModuleLimits, ShaderModuleOptions, ShaderModuleTarget};

impl WgpuCanvasRenderer {
    /// 通用作者Module只投影实际Device能力，不要求Compute支持。
    pub fn shader_module_target(&self) -> Result<ShaderModuleTarget, Error> {
        available_target(self.gpu_context.as_ref().ok_or(Error::ContextMismatch)?)
    }

    /// 从同一真实Device已请求能力投影，不将wgpu Feature位当Naga位。
    pub fn compute_target(&self) -> Result<ShaderModuleTarget, Error> {
        let context = self.gpu_context.as_ref().ok_or(Error::ContextMismatch)?;
        let downlevel = context.downlevel_capabilities().flags;
        if !downlevel.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS) {
            return Err(Error::Unsupported("实际Context没有Compute支持".into()));
        }
        available_target(context)
    }
    /// 独立冷程序事务；返回后释放通用IR。相同handle可反复使用，重复prepare不伪称缓存命中。
    pub fn prepare_compute_program(
        &mut self,
        source: &xor_asset::shader_module_asset::CookedShaderModule,
        r: &ComputeProgramRequest,
        resources: &super::ComputeDispatchRequest,
    ) -> Result<PreparedComputeProgram, Error> {
        crate::canvas_wgpu::async_support::wait_native(
            self.prepare_compute_program_async(source, r, resources),
        )
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn prepare_compute_program_async(
        &mut self,
        source: &xor_asset::shader_module_asset::CookedShaderModule,
        r: &ComputeProgramRequest,
        resources: &super::ComputeDispatchRequest,
    ) -> Result<PreparedComputeProgram, Error> {
        let available = self.compute_target()?;
        let options = ShaderModuleOptions {
            target: source.report().target(),
            limits: ShaderModuleLimits::default(),
        };
        let compiled = compile_cooked(source, available)?;
        let specialized = xor_xsl::shader_module::specialize_shader_stage(
            &compiled,
            &r.entry,
            &r.overrides,
            options.limits,
        )
        .map_err(|e| Error::Invalid(e.to_string()))?;
        let context = self
            .gpu_context
            .as_ref()
            .ok_or(Error::ContextMismatch)?
            .clone();
        let device = context.device();
        let (mut bindings, workgroup) =
            layout::reflect(specialized.reflection(), &device.limits())?;
        let images = super::images::ImageShapes::new(resources, &context)?;
        let sampling_pairs = layout::pairs(specialized.reflection());
        layout::qualify(&mut bindings, &sampling_pairs, resources, &images)?;
        let layout_signature = layout::signature(&bindings)?;
        // prepare只决定BGL；dispatch/Copy范围归plan的唯一完整执行准入。
        let entry = specialized.entry().to_owned();
        let digest = specialized.digest();
        let target = specialized.target();
        let capacity = self.scene.reserve_compute_program()?;
        let started = Instant::now();
        let result = crate::canvas_wgpu::scene::checked_program_creation_async(
            device,
            "author Compute program",
            || {
                // 同一checked Stage只消费一次；Native clone/portable导出均计原prepare窗口。
                let shader_source = source::from_stage(specialized)?;
                let layouts = layout::create(device, &bindings);
                let refs = layouts.iter().map(Some).collect::<Vec<_>>();
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("Xor author Compute pipeline layout"),
                        bind_group_layouts: &refs,
                        immediate_size: 0,
                    });
                let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor cooked author Compute"),
                    source: shader_source,
                });
                let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("Xor author Compute"),
                    layout: Some(&pipeline_layout),
                    module: &module,
                    entry_point: Some(&entry),
                    compilation_options: Default::default(),
                    cache: None,
                });
                Ok::<_, Error>((layouts, pipeline))
            },
        )
        .await
        .map_err(Error::from)
        .and_then(std::convert::identity)
        .and_then(|created| {
            context
                .ensure_available()
                .map_err(crate::canvas_wgpu::CanvasRenderError::GpuDeviceLost)?;
            Ok(created)
        });
        let elapsed = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        let (layouts, pipeline) = match result {
            Ok(created) => created,
            Err(error) => {
                drop(capacity);
                self.scene.observe_compute_program(elapsed, true);
                return Err(error);
            }
        };
        self.scene.observe_compute_program(elapsed, false);
        Ok(PreparedComputeProgram {
            owner: Arc::new(ProgramOwner {
                context,
                pipeline,
                layouts,
                bindings,
                entry,
                digest,
                target,
                workgroup,
                sampling_pairs,
                layout_signature,
                _capacity: capacity,
                #[cfg(test)]
                buffer_creation_attempts: std::sync::atomic::AtomicU64::new(0),
            }),
        })
    }
}

pub(super) use crate::canvas_wgpu::shader_target::available_target;
pub(super) fn compile_cooked(
    source: &xor_asset::shader_module_asset::CookedShaderModule,
    available: ShaderModuleTarget,
) -> Result<Arc<xor_xsl::shader_module::CompiledShaderModule>, Error> {
    let report = source.report();
    if source.compiler_fingerprint() != xor_xsl::shader_module::compiler_fingerprint()
        || report.target().naga29_bits() & !available.naga29_bits() != 0
    {
        return Err(Error::Unsupported(
            "Cook编译器或目标不是当前Host可用子集".into(),
        ));
    }
    let compiled = xor_xsl::shader_module::compile_shader_module(
        source.wgsl(),
        &report.source_proof().main.project_path,
        &ShaderModuleOptions {
            target: report.target(),
            limits: ShaderModuleLimits::default(),
        },
    )
    .map_err(|e| Error::Invalid(e.to_string()))?;
    if compiled.digest() != report.digest() {
        return Err(Error::Invalid("实际Cook生成源与成功程序摘要不同".into()));
    }
    Ok(compiled)
}
