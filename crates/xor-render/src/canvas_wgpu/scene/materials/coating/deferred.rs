//! NoRender只保存已收费owner和基础BG；首次真实消费者才装配完整族。
use super::super::MaterialGpuCache;
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn prepare_deferred_coating(
        &mut self,
        device: &wgpu::Device,
        layout: Option<&wgpu::BindGroupLayout>,
    ) -> u32 {
        if !self.coating_pending {
            return 0;
        }
        let Some(layout) = layout else { return 0 };
        let mut created = 0;
        for (key, material) in &mut self.materials {
            if material.coated_bind_group.is_some() {
                continue;
            }
            let Some(coating) = &material.coating else {
                continue;
            };
            let parameters = material
                ._uniform
                .as_ref()
                .unwrap_or_else(|| &self.parameters.as_ref().expect("Storage同版参数表").buffer);
            let textures = key.textures();
            self.textures.prepare_samplers(
                device,
                textures.clearcoat.as_ref().unwrap().samplers.resolved(),
            );
            let (group, leases) = super::create_coated_binding(
                device,
                layout,
                (
                    parameters,
                    &material.sampling,
                    &material.named,
                    key.named_descriptor(),
                ),
                coating,
                &self.textures,
                &textures,
                self.parameters.is_some(),
            );
            material.coated_bind_group = Some(group);
            material.texture_leases = leases;
            created += 1;
        }
        self.coating_pending = false;
        created
    }
}
