//! 实际128B与Main BG配对观察，禁止裸句柄导致账本提前退款。
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::materials::MaterialGpuCache};
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn test_surface_layer_owners(
        &self,
    ) -> Vec<(wgpu::Buffer, ResourceLease)> {
        let mut result = Vec::new();
        for m in self.materials.values() {
            if let Some(owner) = &m.layers {
                if !result
                    .iter()
                    .any(|(_, l): &(_, ResourceLease)| l.same_allocation(&owner.lease))
                {
                    result.push((owner.buffer.clone(), owner.lease.clone()));
                }
            }
        }
        result
    }
    pub(in crate::canvas_wgpu::scene) fn test_surface_layer_bindings(
        &self,
    ) -> Vec<(wgpu::BindGroup, Vec<ResourceLease>)> {
        self.materials
            .values()
            .filter_map(|m| {
                m.layers_opaque_bind_group
                    .as_ref()
                    .or(m.layers_bind_group.as_ref())
                    .map(|bg| {
                        (
                            bg.clone(),
                            std::iter::once(m.parameter_lease.clone())
                                .chain(std::iter::once(m.sampling.lease.clone()))
                                .chain(m.layers.iter().map(|l| l.lease.clone()))
                                .chain(m.coating.iter().map(|l| l.lease.clone()))
                                .chain(m.specular.iter().map(|l| l.lease.clone()))
                                .chain(m.glass.iter().map(|l| l.lease.clone()))
                                .chain(m.texture_leases.iter().cloned())
                                .collect(),
                        )
                    })
            })
            .collect()
    }
}
