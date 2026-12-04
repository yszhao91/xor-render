//! 仅消费完整获准票据与已准备程序创建7个实际Buffer；无默认种子或PSO创建。
use super::{plan::AdmittedCasterPlan, *};
use wgpu::util::DeviceExt;

impl AdmittedCasterPlan {
    pub(super) fn create(self, program: Arc<CasterProgram>) -> GpuShadowCasters {
        let Self {
            layout,
            catalog,
            graph,
            leases,
            budget,
        } = self;
        assert_eq!(layout.mode, program.mode, "目录与获准程序的索引ABI必须一致");
        let device = program.device();
        let mut stages = vec![0_u8; layout.sizes[STAGES] as usize];
        for level in 0..super::super::visibility::scan::MAX_LEVELS {
            let offset = level * layout.stride as usize;
            stages[offset..offset + 4].copy_from_slice(&(level as u32).to_ne_bytes());
        }
        let mut bases = vec![0_u8; layout.sizes[BASES] as usize];
        if !layout.mode.global_first_instance() {
            for family in 0..layout.routes {
                for (bin, row) in catalog.iter().enumerate() {
                    let offset = (family as usize * catalog.len() + bin) * layout.stride as usize;
                    let value = family * layout.candidates + row[0];
                    bases[offset..offset + 4].copy_from_slice(&value.to_ne_bytes());
                }
            }
        }
        let buffers = std::array::from_fn(|i| {
            let contents = match i {
                CATALOG => Some(bytemuck::cast_slice(&catalog)),
                STAGES => Some(stages.as_slice()),
                BASES => Some(bases.as_slice()),
                _ => None,
            };
            let usage = match i {
                PARAMS => wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                STAGES | BASES => wgpu::BufferUsages::UNIFORM,
                ARGS => wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
                _ => wgpu::BufferUsages::STORAGE,
            } | if cfg!(test) {
                wgpu::BufferUsages::COPY_SRC
            } else {
                wgpu::BufferUsages::empty()
            };
            let buffer = if let Some(contents) = contents {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Xor immutable independent shadow caster directory"),
                    contents,
                    usage,
                })
            } else {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor independent shadow caster output"),
                    size: layout.sizes[i],
                    usage,
                    mapped_at_creation: false,
                })
            };
            assert_eq!(buffer.size(), leases[i].bytes());
            buffer
        });
        let draw_bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor independent shadow caster vertex bindings"),
            layout: &program.draw_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffers[VISIBLE].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buffers[BASES],
                        offset: 0,
                        size: std::num::NonZeroU64::new(16),
                    }),
                },
            ],
        });
        GpuShadowCasters {
            buffers,
            program,
            draw_bindings,
            scan: layout.scan,
            stride: layout.stride,
            candidates: layout.candidates,
            bins: layout.bins,
            family_count: layout.families,
            cascade_count: layout.cascades,
            route_count: layout.routes,
            mode: layout.mode,
            input_cache: RefCell::new(None),
            graph,
            leases,
            budget,
        }
    }
}
