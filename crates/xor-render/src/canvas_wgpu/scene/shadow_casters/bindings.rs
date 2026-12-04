//! 实际输入三表的持久绑定；缓存自身持原Buffer和同一allocation票据。
use super::super::instance_buffers::InstanceBuffers;
use super::*;

pub(super) struct CasterBindings {
    pub(super) binding: wgpu::BindGroup,
    inputs: [wgpu::Buffer; 3],
    pub(super) leases: Arc<[ResourceLease]>,
}

impl GpuShadowCasters {
    /// 内部封闭目录只在创建它的实际Device域使用；Buffer Eq仅作该域内真实资源比较。
    pub(super) fn bindings(
        &self,
        instances: &InstanceBuffers,
    ) -> (wgpu::BindGroup, Arc<[ResourceLease]>) {
        let tables = instances
            .storage_buffers()
            .expect("独立caster要求Storage实例表");
        let inputs = [
            instances.bounds_buffer().expect("实际世界bounds"),
            tables[2],
            tables[3],
        ];
        let mut cache = self.input_cache.borrow_mut();
        if let Some(current) = cache.as_ref() {
            if inputs.iter().zip(&current.inputs).all(|(a, b)| *a == b) {
                return (current.binding.clone(), current.leases.clone());
            }
        }
        let buffers = [
            inputs[0],
            inputs[1],
            inputs[2],
            &self.buffers[CATALOG],
            &self.buffers[VISIBLE],
            &self.buffers[ARGS],
            &self.buffers[SCRATCH],
        ];
        let mut entries = buffers
            .iter()
            .enumerate()
            .map(|(binding, b)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>();
        for (binding, index, size) in [(7, PARAMS, 176), (8, STAGES, 16)] {
            entries.push(wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.buffers[index],
                    offset: 0,
                    size: std::num::NonZeroU64::new(size),
                }),
            });
        }
        let binding = self
            .program
            .device()
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor actual independent caster Compute bindings"),
                layout: &self.program.compute.layout,
                entries: &entries,
            });
        let input_leases = instances.storage_leases().expect("实际Storage票据");
        let leases: Arc<[ResourceLease]> = vec![
            instances.bounds_lease().expect("实际bounds票据").clone(),
            input_leases[2].clone(),
            input_leases[3].clone(),
        ]
        .into();
        *cache = Some(CasterBindings {
            binding: binding.clone(),
            inputs: inputs.map(Clone::clone),
            leases: leases.clone(),
        });
        (binding, leases)
    }
}
