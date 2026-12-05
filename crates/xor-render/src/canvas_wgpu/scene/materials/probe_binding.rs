//! 只借原已成功材质绑定；同步诊断的&Renderer一直保有全部GPU与预算owner。
pub(in crate::canvas_wgpu::scene) struct ProbeBinding {
    pub(in crate::canvas_wgpu::scene) bind_group: wgpu::BindGroup,
    _resources: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    _fine: std::sync::Arc<super::super::terrain::surface_normals::NormalBindingOwner>,
}

impl super::MaterialGpuCache {
    /// Attributes实际uniform由原key签名创建；诊断不能重建作者参数来猜当前GPU值。
    pub(in crate::canvas_wgpu::scene) fn probe_uniform_parameters(
        &self,
        key: &super::MaterialBindingKey,
    ) -> Option<super::MaterialParameters> {
        self.materials.get(key)?;
        let words = key.parameters.as_ref()?;
        Some(bytemuck::pod_read_unaligned(bytemuck::cast_slice(words)))
    }
    pub(in crate::canvas_wgpu::scene) fn probe_binding(
        &self,
        key: &super::MaterialBindingKey,
    ) -> Option<ProbeBinding> {
        let material = self.materials.get(key)?;
        let mut resources = material.texture_leases.clone();
        resources.extend([
            material.named.lease.clone(),
            material.parameter_lease.clone(),
            material.sampling.lease.clone(),
        ]);
        Some(ProbeBinding {
            bind_group: material.bind_group.clone(),
            _resources: resources,
            _fine: material.normal.clone()?,
        })
    }
}
