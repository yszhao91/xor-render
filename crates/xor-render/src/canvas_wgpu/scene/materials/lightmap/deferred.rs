//! 真PSO发布后构建同来源BG；NoRender不提前创建layout或清除旧GPU reader。
use super::super::{MaterialBindingKey, MaterialGpuCache};
use crate::canvas_wgpu::{scene::pipeline::ScenePipelines, uploads::FrameUploads};
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn prepare_deferred_lightmaps(
        &mut self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> u32 {
        if !self.lightmap_pending {
            return 0;
        }
        let mut count = 0;
        for (key, m) in &mut self.materials {
            if key.lightmap().is_none() {
                continue;
            }
            let k = crate::canvas_wgpu::scene::pipeline::main_layers::key(key, false);
            let params = m
                ._uniform
                .as_ref()
                .unwrap_or_else(|| &self.parameters.as_ref().expect("同Storage表").buffer);
            for glass in [false, true] {
                if glass && !key.glass() {
                    continue;
                }
                if (if glass {
                    &m.lightmap_bind_group
                } else {
                    &m.lightmap_opaque_bind_group
                })
                .is_some()
                {
                    continue;
                }
                let Some(layout) = p.main_layer_material_layout(if glass { k } else { k & !4 })
                else {
                    continue;
                };
                let (bg, leases) = super::bindings::create(
                    device,
                    layout,
                    params,
                    m,
                    &self.textures,
                    key,
                    self.parameters.is_some(),
                    glass,
                );
                m.texture_leases = super::super::bindings::unique_leases(
                    m.texture_leases.iter().chain(leases.iter()),
                );
                if glass {
                    m.lightmap_bind_group = Some(bg);
                } else {
                    m.lightmap_opaque_bind_group = Some(bg);
                }
                count += 1;
            }
        }
        self.lightmap_pending = self.materials.iter().any(|(key, m)| {
            key.lightmap().is_some()
                && (m.lightmap_opaque_bind_group.is_none()
                    || (key.glass() && m.lightmap_bind_group.is_none()))
        });
        count
    }
    pub(in crate::canvas_wgpu::scene) fn lightmap_bind_group_with_resources<'a>(
        &'a self,
        key: &MaterialBindingKey,
        uploads: &mut FrameUploads<'_>,
        glass: bool,
    ) -> &'a wgpu::BindGroup {
        self.main_bind_group_with_resources(key, uploads);
        let m = self.materials.get(key).expect("已准备同实际key");
        if let Some(g) = m.glass.as_ref().filter(|_| glass) {
            uploads.retain_frame_resource(g.lease.clone());
        }
        if let Some(l) = &m.layers {
            uploads.retain_frame_resource(l.lease.clone());
        }
        (if glass {
            m.lightmap_bind_group.as_ref()
        } else {
            m.lightmap_opaque_bind_group.as_ref()
        })
        .expect("本次实际Main Lightmap已联合准入")
    }
}
