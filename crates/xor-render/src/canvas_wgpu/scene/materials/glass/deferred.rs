//! NoRender仅收费实际96B；完整PSO准入成功后才创建匹配glass布局的BG。
use super::super::MaterialGpuCache;
use super::{GlassBindingInputs, create_glass_binding};
use crate::canvas_wgpu::uploads::FrameUploads;
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn glass_graph_buffers(
        &self,
    ) -> std::sync::Arc<[crate::production::GlassGraphBuffer]> {
        self.glass_graph.clone()
    }
    pub(in crate::canvas_wgpu::scene) fn prepare_deferred_glass(
        &mut self,
        device: &wgpu::Device,
        layouts: [Option<&wgpu::BindGroupLayout>; 4],
    ) -> u32 {
        if !self.glass_pending {
            return 0;
        }
        let mut created = 0;
        for (key, m) in &mut self.materials {
            if m.glass_bind_group.is_some() {
                continue;
            }
            let (Some(owner), Some(layout)) = (
                &m.glass,
                layouts[usize::from(key.coated()) + 2 * usize::from(key.specular_textured())],
            ) else {
                continue;
            };
            let textures = key.textures();
            self.textures.prepare_samplers(device, key.glass.samplers);
            let parameters = m
                ._uniform
                .as_ref()
                .unwrap_or_else(|| &self.parameters.as_ref().expect("Storage同版材质表").buffer);
            let (bg, leases) = create_glass_binding(
                device,
                layout,
                GlassBindingInputs {
                    parameters,
                    base: &m.sampling,
                    named: &m.named,
                    descriptor: m.named_descriptor,
                    coat: m.coating.as_deref(),
                    specular: m.specular.as_deref(),
                    glass: owner,
                    cache: &self.textures,
                    textures: &textures,
                    storage: self.parameters.is_some(),
                },
            );
            m.glass_bind_group = Some(bg);
            m.texture_leases = leases;
            created += 1;
        }
        self.glass_pending = self
            .materials
            .values()
            .any(|m| m.glass.is_some() && m.glass_bind_group.is_none());
        created
    }
    pub(in crate::canvas_wgpu::scene) fn glass_bind_group_with_resources<'a>(
        &'a self,
        key: &super::super::MaterialBindingKey,
        uploads: &mut FrameUploads<'_>,
    ) -> &'a wgpu::BindGroup {
        self.main_bind_group_with_resources(key, uploads);
        let m = self.materials.get(key).unwrap();
        uploads.retain_frame_resource(m.glass.as_ref().expect("活跃玻璃96B").lease.clone());
        m.glass_bind_group
            .as_ref()
            .expect("实际Render的glass族已经联合准入")
    }
}
