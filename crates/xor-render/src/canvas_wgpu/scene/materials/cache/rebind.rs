//! 参数表扩容只重绑现有资源，不重建作者纹理与96B不可变采样owner。
use super::super::{
    bindings::create_binding_with_normal, coating::create_coated_binding,
    specular::create_specular_binding, MaterialGpuCache, ParameterOwner,
};
use crate::canvas_wgpu::resource_budget::ResourceLease;
impl MaterialGpuCache {
    /// 稀少的参数表扩容仅重绑常驻纹理组合，不扫描对象或重新上传纹理。
    pub(in crate::canvas_wgpu::scene) fn rebind_parameters(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        coated_layout: Option<&wgpu::BindGroupLayout>,
        specular_layouts: [Option<&wgpu::BindGroupLayout>; 2],
        parameters: &wgpu::Buffer,
        parameter_lease: &ResourceLease,
    ) -> u32 {
        assert_eq!(parameters.size(), parameter_lease.bytes());
        if self.parameters.as_ref().is_some_and(|owner| {
            owner.buffer == *parameters && owner.lease.same_allocation(parameter_lease)
        }) {
            return 0;
        }
        self.parameters = Some(ParameterOwner {
            buffer: parameters.clone(),
            lease: parameter_lease.clone(),
        });
        let mut created = 0;
        for (key, material) in &mut self.materials {
            let (bind_group, texture_leases) = create_binding_with_normal(
                device,
                layout,
                (
                    parameters,
                    &material.sampling,
                    &material.named,
                    key.named_descriptor(),
                ),
                &self.textures,
                &key.textures(),
                true,
                "Xor 扩容后的材质参数绑定",
                material.normal.as_deref(),
            );
            let (coated_bind_group, texture_leases) =
                if let (Some(coating), Some(coated_layout)) = (&material.coating, coated_layout) {
                    let (group, leases) = create_coated_binding(
                        device,
                        coated_layout,
                        (
                            parameters,
                            &material.sampling,
                            &material.named,
                            material.named_descriptor,
                        ),
                        coating,
                        &self.textures,
                        &key.textures(),
                        true,
                    );
                    (Some(group), leases)
                } else {
                    (None, texture_leases)
                };
            let (specular_bind_group, texture_leases) =
                if let (Some(specular), Some(specular_layout)) = (
                    &material.specular,
                    specular_layouts[usize::from(key.coated())],
                ) {
                    let (group, leases) = create_specular_binding(
                        device,
                        specular_layout,
                        (
                            parameters,
                            &material.sampling,
                            &material.named,
                            material.named_descriptor,
                        ),
                        material.coating.as_deref(),
                        specular,
                        &self.textures,
                        &key.textures(),
                        true,
                    );
                    (Some(group), leases)
                } else {
                    (None, texture_leases)
                };
            // 参数owner改变时玻璃BG也必须失效；随后统一prepare_deferred借新144B。
            material.control_bind_group = None;
            material.layers_bind_group = None;
            material.layers_opaque_bind_group = None;
            self.layers_pending |= material.layers.is_some();
            material.glass_bind_group = None;
            self.glass_pending |= material.glass.is_some();
            material.specular_bind_group = specular_bind_group;
            created += u32::from(material.specular_bind_group.is_some());
            created += 1 + u32::from(coated_bind_group.is_some());
            material.coated_bind_group = coated_bind_group;
            material.bind_group = bind_group;
            material.texture_leases = texture_leases;
            material.parameter_lease = parameter_lease.clone();
        }
        self.coating_pending = self
            .materials
            .values()
            .any(|m| m.coating.is_some() && m.coated_bind_group.is_none());
        self.specular_pending = self
            .materials
            .values()
            .any(|m| m.specular.is_some() && m.specular_bind_group.is_none());
        created
    }
}
