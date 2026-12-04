//! Select与候选扫描使用分开的绑定布局；旧可见性layout/Shader保持字节不变。
use super::super::IndirectIndexMode;
use super::abi::PARAM_BYTES;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu::scene) struct LodCapabilities {
    supported: bool,
}

impl LodCapabilities {
    /// 只读取实际requested Device能力，不创建Shader/Buffer或依赖Adapter的较大限额。
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Self {
        Self::from_limits(
            &device.limits(),
            device.adapter_info().backend,
            super::super::super::instance_binding::storage_instances(device),
        )
    }

    pub(in crate::canvas_wgpu::scene) fn supported(self) -> bool {
        self.supported
    }

    pub(super) fn from_limits(
        limits: &wgpu::Limits,
        backend: wgpu::Backend,
        storage: bool,
    ) -> Self {
        Self {
            supported: storage
                && limits.max_storage_buffers_per_shader_stage >= 8
                && limits.max_bindings_per_bind_group >= 10
                && limits.max_bind_groups >= 4
                && limits.max_dynamic_uniform_buffers_per_pipeline_layout >= 2
                && limits.max_uniform_buffers_per_shader_stage >= 2
                && limits.max_uniform_buffer_binding_size >= PARAM_BYTES
                && limits.max_compute_invocations_per_workgroup >= 64
                && limits.max_compute_workgroup_size_x >= 64
                && limits.max_compute_workgroup_storage_size >= 256
                && limits.max_compute_workgroups_per_dimension > 0
                && backend != wgpu::Backend::Gl,
        }
    }
}

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct LodPipelines {
    /// 本代PSO与绑定实际使用的设备owner；克隆沿用同一Arc，禁止外传裸Device替换。
    pub(super) device_owner: Arc<wgpu::Device>,
    pub(super) index_mode: IndirectIndexMode,
    pub(super) select_layout: wgpu::BindGroupLayout,
    pub(super) count_layout: wgpu::BindGroupLayout,
    pub(super) select: wgpu::ComputePipeline,
    pub(super) cull: wgpu::ComputePipeline,
    pub(super) scan: wgpu::ComputePipeline,
    pub(super) scatter: wgpu::ComputePipeline,
    pub(super) arguments: wgpu::ComputePipeline,
}

impl LodPipelines {
    /// 合同只观察已存在的实际PSO；不创建资源，也不拿局部数字冒充程序身份。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_compute_pipelines(
        &self,
    ) -> [wgpu::ComputePipeline; 5] {
        [
            self.select.clone(),
            self.cull.clone(),
            self.scan.clone(),
            self.scatter.clone(),
            self.arguments.clone(),
        ]
    }

    /// root完成能力和共同业务准入后创建一次，不为每个Scene资源修订重编PSO。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Self {
        Self::new_with_mode(device, IndirectIndexMode::default())
    }

    /// PSO代次同时固定indirect地址合同；不能向已创建的PSO临时切换目录模式。
    pub(in crate::canvas_wgpu::scene) fn new_with_mode(
        device: &wgpu::Device,
        index_mode: IndirectIndexMode,
    ) -> Self {
        let device_owner = Arc::new(device.clone());
        let device = device_owner.as_ref();
        let select_layout = layout(device, true);
        let count_layout = layout(device, false);
        let select_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor GPU per-source screen-error LOD"),
            source: wgpu::ShaderSource::Wgsl(super::shader_source::select().into()),
        });
        let count_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor GPU candidate-domain LOD compaction"),
            source: wgpu::ShaderSource::Wgsl(super::shader_source::count().into()),
        });
        let select = pipeline(
            device,
            &select_layout,
            &select_shader,
            "select_lod",
            index_mode,
        );
        let cull = pipeline(
            device,
            &count_layout,
            &count_shader,
            "cull_scan",
            index_mode,
        );
        let scan = pipeline(
            device,
            &count_layout,
            &count_shader,
            "scan_levels",
            index_mode,
        );
        let scatter = pipeline(
            device,
            &count_layout,
            &count_shader,
            "scatter_visible",
            index_mode,
        );
        let arguments = pipeline(
            device,
            &count_layout,
            &count_shader,
            "write_arguments",
            index_mode,
        );
        Self {
            device_owner,
            index_mode,
            select_layout,
            count_layout,
            select,
            cull,
            scan,
            scatter,
            arguments,
        }
    }
}

pub(in crate::canvas_wgpu::scene) fn layout(
    device: &wgpu::Device,
    select: bool,
) -> wgpu::BindGroupLayout {
    let storage_count = if select { 7 } else { 8 };
    let mut entries = Vec::new();
    for binding in 0..storage_count {
        let read_only = if select {
            binding < 5
        } else {
            binding < 4 || binding == 7
        };
        entries.push(wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
    }
    for (binding, size) in if select {
        vec![(7, PARAM_BYTES)]
    } else {
        vec![(8, PARAM_BYTES), (9, 16)]
    } {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: std::num::NonZeroU64::new(size),
            },
            count: None,
        });
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor separate source/candidate LOD bindings"),
        entries: &entries,
    })
}

fn pipeline(
    device: &wgpu::Device,
    bindings: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    entry: &str,
    index_mode: IndirectIndexMode,
) -> wgpu::ComputePipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &[Some(bindings)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        module: shader,
        entry_point: Some(entry),
        compilation_options: wgpu::PipelineCompilationOptions {
            // Select的Shader没有此override；只在Count的参数生成入口专门化。
            constants: if entry == "write_arguments" {
                index_mode.constants()
            } else {
                &[]
            },
            ..Default::default()
        },
        cache: None,
    })
}
