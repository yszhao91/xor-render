//! 已获准CPU计划的GPU创建；沿用mapped初始化和绑定布局，不暗中编码上传或更改算法。
use super::super::{hierarchy::HierarchyState, raster::draw_layout};
use super::plan::AdmittedVisibilityMeshPlan;
use super::VisibilityScene;
use wgpu::util::DeviceExt;

impl AdmittedVisibilityMeshPlan {
    /// 调用方须先完成全部容量/上传准入；消费计划后才创建Buffer和BindGroup。
    /// create_*的设备错误仍由wgpu报告，描述预算通过不能证明native OOM不会发生。
    pub(in crate::canvas_wgpu::scene) fn create(self, device: &wgpu::Device) -> VisibilityScene {
        debug_assert_eq!(self.capacity_bytes, self.plan.capacity_bytes);
        let Self { plan, leases, .. } = self;
        let super::super::budget::VisibilityLeases {
            directory,
            hierarchy,
        } = leases;
        let catalog = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Xor immutable geometry draw-bin catalog"),
            contents: bytemuck::cast_slice(&plan.catalog),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let visible = buffer(
            device,
            "Xor per-view visible draw references",
            plan.layout.sizes[0],
            wgpu::BufferUsages::STORAGE,
        );
        let args = buffer(
            device,
            "Xor per-view indexed indirect args",
            plan.layout.sizes[1],
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
        );
        let bases = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Xor immutable per-bin visible offsets"),
            contents: &plan.bases,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let draw_bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor visible-index vertex bindings"),
            layout: &draw_layout(device),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: visible.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &bases,
                        offset: 0,
                        size: std::num::NonZeroU64::new(16),
                    }),
                },
            ],
        });
        let stats_bytes = plan.tree.as_ref().map_or(0, |tree| tree.stats_bytes());
        let scratch = buffer(
            device,
            "Xor hierarchical visibility prefix scan",
            plan.layout.scan.bytes + stats_bytes,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );
        let scan_stages = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Xor immutable scan-level selectors"),
            contents: &plan.stages,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        debug_assert_eq!(bases.size(), directory.bases.bytes());
        VisibilityScene {
            previous: Default::default(),
            order_instances: plan.order_instances,
            depth_runs: plan.depth_runs,
            hierarchy: plan.tree.map(|tree| {
                HierarchyState::new(
                    device,
                    tree,
                    plan.layout.scan.bytes,
                    hierarchy.expect("空间树与同次获准凭证必须匹配"),
                )
            }),
            scan: plan.layout.scan,
            scratch,
            scan_stages,
            catalog,
            visible,
            args,
            draw_count: None,
            draw_bindings,
            draw_stride: plan.layout.stride,
            candidates: plan.layout.candidates,
            bins: plan.layout.bins,
            index_mode: plan.layout.index_mode,
            capacity_bytes: plan.capacity_bytes,
            leases: directory,
        }
    }
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}
