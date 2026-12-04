//! 已获准计划创建持久目录/视口输出；初始化mapped，不隐式Queue写或重建对象表。
use super::{LodResourcePlan, bindings::LodBindingCache, execution::LodPhase, layout::LodLayout};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::MAX_VIEWPORTS};
use wgpu::util::DeviceExt;

pub(in crate::canvas_wgpu::scene) struct LodVisibility {
    pub(in crate::canvas_wgpu::scene) terrain:
        Option<crate::canvas_wgpu::scene::terrain::TerrainVisibility>,
    pub(in crate::canvas_wgpu::scene) capacity_bytes: u64,
    pub(super) layout: LodLayout,
    pub(super) base_batches: Vec<u32>,
    pub(super) sources: wgpu::Buffer,
    pub(super) errors: wgpu::Buffer,
    pub(super) catalog: wgpu::Buffer,
    pub(super) selected: wgpu::Buffer,
    pub(super) history: wgpu::Buffer,
    pub(super) visible: wgpu::Buffer,
    pub(super) args: wgpu::Buffer,
    /// 与原Args实际版本共同持有；NoRender新目录待真实Render准入后才安装。
    pub(in crate::canvas_wgpu::scene) draw_count:
        Option<super::super::super::draw_count::GpuDrawCount>,
    pub(super) params: wgpu::Buffer,
    pub(super) selectors: wgpu::Buffer,
    pub(super) scratch: wgpu::Buffer,
    pub(super) bases: wgpu::Buffer,
    /// 与layout.sizes同序；别名只克隆现有票据，不重复收费。
    pub(super) leases: [ResourceLease; 11],
    pub(super) draw_bindings: wgpu::BindGroup,
    pub(super) binding_cache: Option<LodBindingCache>,
    /// 目录固定的真实阶段序列，不能在每帧重建Vec。
    pub(super) phases: Vec<LodPhase>,
}

impl LodVisibility {
    pub(in crate::canvas_wgpu::scene) fn hlod_catalog(&self) -> (&wgpu::Buffer, &ResourceLease) {
        (&self.catalog, &self.leases[2])
    }
    /// 真实当前逐view选层和同一分配票据；供运动VS与提交候选捕获读取。
    pub(in crate::canvas_wgpu::scene) fn temporal_selected(
        &self,
    ) -> (&wgpu::Buffer, &ResourceLease, u32) {
        (&self.selected, &self.leases[3], self.layout.source_count)
    }
    /// 即使bases已被绑定组持有，也读取其实际Buffer.size，不能只用计划数字代替。
    pub(in crate::canvas_wgpu::scene) fn actual_buffer_sizes(&self) -> [u64; 11] {
        let sizes = [
            self.sources.size(),
            self.errors.size(),
            self.catalog.size(),
            self.selected.size(),
            self.visible.size(),
            self.args.size(),
            self.bases.size(),
            self.params.size(),
            self.selectors.size(),
            self.scratch.size(),
            self.history.size(),
        ];
        debug_assert_eq!(sizes, self.leases.each_ref().map(ResourceLease::bytes));
        sizes
    }
}

impl LodResourcePlan {
    /// 必须消费与实际mesh/refs未来版本相同的计划；调用者已完成全帧prepare/容量准入。
    pub(in crate::canvas_wgpu::scene) fn create(self, device: &wgpu::Device) -> LodVisibility {
        let sizes = self.layout.sizes;
        let phases = super::execution::phase_plan(self.layout.source_count, self.layout.scan.count);
        let sources = immutable(
            device,
            "Xor LOD source descriptors",
            bytemuck::cast_slice(&self.sources),
            sizes[0],
        );
        let errors = immutable(
            device,
            "Xor authored local LOD errors",
            bytemuck::cast_slice(&self.errors),
            sizes[1],
        );
        let catalog = immutable(
            device,
            "Xor ordered LOD physical fragment bins",
            bytemuck::cast_slice(&self.catalog),
            sizes[2],
        );
        let selected = writable(
            device,
            "Xor per-view selected source levels",
            sizes[3],
            false,
        );
        // 未初始化Buffer的首次GPU读由wgpu保证零值；不生成上传journal。
        let history = writable(
            device,
            "Xor identity-checked per-view LOD history",
            sizes[10],
            false,
        );
        let visible = writable(
            device,
            "Xor per-view visible original source refs",
            sizes[4],
            false,
        );
        let args = writable(device, "Xor per-view LOD indexed args", sizes[5], true);
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor per-view LOD parameters"),
            size: sizes[7],
            usage: wgpu::BufferUsages::UNIFORM
                | wgpu::BufferUsages::COPY_DST
                | if cfg!(test) {
                    wgpu::BufferUsages::COPY_SRC
                } else {
                    wgpu::BufferUsages::empty()
                },
            mapped_at_creation: false,
        });
        let mut bases = vec![0_u8; sizes[6] as usize];
        if !self.layout.index_mode.global_first_instance() {
            for view in 0..MAX_VIEWPORTS {
                let bins = self.layout.bin_count as usize;
                for (bin, row) in self.catalog[..bins].iter().enumerate() {
                    let offset = (view * bins + bin) as u64 * self.layout.stride;
                    let base = view as u32 * self.layout.candidate_count + row[0];
                    bases[offset as usize..offset as usize + 4]
                        .copy_from_slice(&base.to_ne_bytes());
                }
            }
        }
        let bases = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Xor immutable LOD visible offsets"),
            contents: &bases,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let draw_bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor original source refs after LOD compaction"),
            layout: &super::super::raster::draw_layout(device),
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
        let mut selectors = vec![0_u8; sizes[8] as usize];
        for level in 0..6 {
            let offset = level as u64 * self.layout.stride;
            selectors[offset as usize..offset as usize + 4]
                .copy_from_slice(&(level as u32).to_ne_bytes());
        }
        let selectors = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Xor immutable LOD scan stages"),
            contents: &selectors,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let scratch = writable(device, "Xor candidate-domain LOD prefix", sizes[9], false);
        LodVisibility {
            terrain: self.terrain.map(|p| p.create(device)),
            capacity_bytes: self.capacity_bytes,
            layout: self.layout,
            base_batches: self.base_batches,
            sources,
            errors,
            catalog,
            selected,
            history,
            visible,
            args,
            draw_count: None,
            params,
            selectors,
            scratch,
            bases,
            leases: self.leases,
            draw_bindings,
            binding_cache: None,
            phases,
        }
    }
}

fn immutable(device: &wgpu::Device, label: &str, bytes: &[u8], size: u64) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: true,
    });
    {
        let mut range = buffer.slice(..).get_mapped_range_mut();
        range.slice(..).fill(0);
        range.slice(..bytes.len()).copy_from_slice(bytes);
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
