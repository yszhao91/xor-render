//! NoRender保128B实费，实际PSO整体发布后才创建Main扩展BG；Surface/Shadow不换布局。
use super::super::{MaterialBindingKey, MaterialGpuCache};
use crate::canvas_wgpu::{scene::pipeline::ScenePipelines, uploads::FrameUploads};
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn prepare_deferred_surface_layers(
        &mut self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> u32 {
        if !self.layers_pending {
            return 0;
        }
        let mut count = 0;
        for (key, m) in &mut self.materials {
            if m.layers.is_none() || key.lightmap().is_some() {
                continue;
            }
            let k = crate::canvas_wgpu::scene::pipeline::main_layers::key(key, false);
            let t = key.textures();
            self.textures.prepare_samplers(device, key.layers.samplers);
            let params = m
                ._uniform
                .as_ref()
                .unwrap_or_else(|| &self.parameters.as_ref().expect("Storage同版表").buffer);
            for glass_pass in [false, true] {
                if glass_pass && !key.glass() {
                    continue;
                }
                let ready = if glass_pass {
                    m.layers_bind_group.is_some()
                } else {
                    m.layers_opaque_bind_group.is_some()
                };
                if ready {
                    continue;
                }
                let Some(layout) =
                    p.main_layer_material_layout(if glass_pass { k } else { k & !4 })
                else {
                    continue;
                };
                let (group, leases) = super::bindings::create(
                    device,
                    layout,
                    params,
                    m,
                    &self.textures,
                    &t,
                    self.parameters.is_some(),
                    glass_pass,
                );
                if glass_pass {
                    m.layers_bind_group = Some(group);
                } else {
                    m.layers_opaque_bind_group = Some(group);
                }
                // 所有族同一像素资源；Glass族含额外两图时必须保持较完整的票据目录。
                m.texture_leases = super::super::bindings::unique_leases(
                    m.texture_leases.iter().chain(leases.iter()),
                );
                count += 1;
            }
        }
        self.layers_pending = self.materials.iter().any(|(key, m)| {
            key.lightmap().is_none()
                && m.layers.is_some()
                && (m.layers_opaque_bind_group.is_none()
                    || (m.glass.is_some() && m.layers_bind_group.is_none()))
        });
        count
    }
    pub(in crate::canvas_wgpu::scene) fn surface_layer_bind_group_with_resources<'a>(
        &'a self,
        key: &MaterialBindingKey,
        uploads: &mut FrameUploads<'_>,
        glass_pass: bool,
    ) -> &'a wgpu::BindGroup {
        if glass_pass {
            self.glass_bind_group_with_resources(key, uploads);
        } else {
            self.main_bind_group_with_resources(key, uploads);
        }
        let m = self.materials.get(key).unwrap();
        uploads.retain_frame_resource(m.layers.as_ref().expect("实际128B").lease.clone());
        if glass_pass {
            m.layers_bind_group.as_ref()
        } else {
            m.layers_opaque_bind_group.as_ref()
        }
        .expect("实际Main三槽族已准入")
    }
}
