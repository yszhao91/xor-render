//! NoRender保存已获准96B；实际Render才在原联合PSO准入之后创建两图绑定。
use super::super::MaterialGpuCache;
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn prepare_deferred_specular(
        &mut self,
        device: &wgpu::Device,
        layouts: [Option<&wgpu::BindGroupLayout>; 2],
    ) -> u32 {
        if !self.specular_pending {
            return 0;
        }
        let mut created = 0;
        for (key, material) in &mut self.materials {
            if material.specular_bind_group.is_some() {
                continue;
            }
            let (Some(owner), Some(layout)) =
                (&material.specular, layouts[usize::from(key.coated())])
            else {
                continue;
            };
            let parameters = material
                ._uniform
                .as_ref()
                .unwrap_or_else(|| &self.parameters.as_ref().expect("Storage同版参数表").buffer);
            let textures = key.textures();
            if let Some(coat) = &textures.clearcoat {
                self.textures
                    .prepare_samplers(device, coat.samplers.resolved());
            }
            self.textures.prepare_samplers(
                device,
                textures.specular.as_ref().unwrap().samplers.resolved(),
            );
            let (group, leases) = super::create_specular_binding(
                device,
                layout,
                (
                    parameters,
                    &material.sampling,
                    &material.named,
                    key.named_descriptor(),
                ),
                material.coating.as_deref(),
                owner,
                &self.textures,
                &textures,
                self.parameters.is_some(),
            );
            material.specular_bind_group = Some(group);
            material.texture_leases = leases;
            created += 1;
        }
        self.specular_pending = self
            .materials
            .values()
            .any(|m| m.specular.is_some() && m.specular_bind_group.is_none());
        created
    }
}
