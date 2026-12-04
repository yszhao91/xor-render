//! 七份实际GPU分配与原source Args票据闭合；创建只消费获准计划，不追加reserve。
use super::{compute::DrawCountProgram, AdmittedDrawCountPlan, DrawCountCatalog, DrawCountLayout};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene) struct GpuDrawCount {
    // BG先释放，Buffer句柄随后释放，费用票据最后释放；命令host另持Read票据。
    pub(super) bindings: wgpu::BindGroup,
    pub(super) program: Arc<DrawCountProgram>,
    pub(super) source_args: wgpu::Buffer,
    pub(super) buffers: [wgpu::Buffer; 7],
    pub(super) source_lease: ResourceLease,
    pub(super) leases: [ResourceLease; 7],
    pub(super) catalog: Arc<DrawCountCatalog>,
    pub(super) layout: DrawCountLayout,
    #[cfg(test)]
    pub(super) prepare_cpu_ns: u64,
}

impl GpuDrawCount {
    /// 私有producer安装点提供实际Args与同allocation票据，不允许任意public裸资源拼装。
    pub(in crate::canvas_wgpu::scene) fn create(
        program: Arc<DrawCountProgram>,
        source_args: &wgpu::Buffer,
        source_lease: &ResourceLease,
        plan: AdmittedDrawCountPlan,
    ) -> Self {
        // 程序已由调用方先取得；这里的有限计时只涵盖七Buffer/初始化/BG工厂。
        #[cfg(test)]
        let started = web_time::Instant::now();
        let device = program.device();
        let AdmittedDrawCountPlan {
            catalog,
            layout,
            leases,
            ..
        } = plan;
        assert_eq!(source_args.size(), source_lease.bytes());
        assert_eq!(source_args.size(), layout.source_args_bytes);
        let buffers = [
            immutable(
                device,
                "Xor draw-count original command entries",
                layout.sizes[0],
                bytemuck::cast_slice(&catalog.entries),
                wgpu::BufferUsages::STORAGE,
            ),
            immutable(
                device,
                "Xor draw-count immutable compatible chunks",
                layout.sizes[1],
                bytemuck::cast_slice(&catalog.runs),
                wgpu::BufferUsages::STORAGE,
            ),
            writable(
                device,
                "Xor draw-count independent M-domain prefix",
                layout.sizes[2],
                false,
            ),
            writable(
                device,
                "Xor stable packed indexed arguments",
                layout.sizes[3],
                true,
            ),
            writable(
                device,
                "Xor actual per-view active draw counts",
                layout.sizes[4],
                true,
            ),
            immutable(
                device,
                "Xor immutable per-view draw-count parameters",
                layout.sizes[5],
                &super::params::parameters(&catalog, &layout),
                wgpu::BufferUsages::UNIFORM,
            ),
            immutable(
                device,
                "Xor immutable draw-count scan stages",
                layout.sizes[6],
                &super::params::stages(&layout),
                wgpu::BufferUsages::UNIFORM,
            ),
        ];
        debug_assert_eq!(
            buffers.each_ref().map(wgpu::Buffer::size),
            leases.each_ref().map(ResourceLease::bytes)
        );
        let bindings = super::bindings::create(&program, source_args, &buffers);
        Self {
            bindings,
            program,
            source_args: source_args.clone(),
            buffers,
            source_lease: source_lease.clone(),
            leases,
            catalog,
            layout,
            #[cfg(test)]
            prepare_cpu_ns: u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn buffer_sizes(&self) -> [u64; 7] {
        let sizes = self.buffers.each_ref().map(wgpu::Buffer::size);
        debug_assert_eq!(sizes, self.leases.each_ref().map(ResourceLease::bytes));
        sizes
    }

    pub(in crate::canvas_wgpu::scene) fn leases(&self) -> &[ResourceLease; 7] {
        &self.leases
    }

    pub(in crate::canvas_wgpu::scene) fn catalog(&self) -> &Arc<DrawCountCatalog> {
        &self.catalog
    }

    pub(in crate::canvas_wgpu::scene) fn layout(&self) -> &DrawCountLayout {
        &self.layout
    }

    pub(in crate::canvas_wgpu::scene) fn source_args_lease(&self) -> &ResourceLease {
        &self.source_lease
    }
}

fn immutable(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: true,
    });
    {
        let mut mapped = buffer.slice(..).get_mapped_range_mut();
        mapped.slice(..).fill(0);
        mapped.slice(..bytes.len()).copy_from_slice(bytes);
    }
    buffer.unmap();
    buffer
}

fn writable(device: &wgpu::Device, label: &str, size: u64, indirect: bool) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | if indirect {
                wgpu::BufferUsages::INDIRECT
            } else {
                wgpu::BufferUsages::empty()
            },
        mapped_at_creation: false,
    })
}
