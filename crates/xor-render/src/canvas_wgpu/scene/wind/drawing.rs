//! 真正逐批路由复用原场景表/灯表：Wind→非Wind也恢复原G0，不污染天空/工具。
use crate::canvas_wgpu::{
    scene::{instance_binding::SceneBindGroup, SceneRenderer},
    uploads::FrameUploads,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn bind_wind_scene<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        recipe: Option<u32>,
        slot: u32,
        shadow: bool,
    ) -> u32 {
        if self.mesh.wind_recipes.is_empty() {
            return 0;
        }
        let base = if shadow {
            super::super::MAX_VIEWPORTS
        } else {
            slot as usize
        };
        let binding: &SceneBindGroup = if let Some(recipe) = recipe {
            &self.wind.bindings[recipe as usize][base]
        } else if shadow {
            &self.uniform_bind_group
        } else {
            self.light_binding(slot as usize)
        };
        binding.retain_resources(uploads);
        pass.set_bind_group(0, binding.gpu(), &[self.view_uniforms.offset(slot)]);
        1
    }
    pub(in crate::canvas_wgpu::scene) fn wind_shadow_pipeline(
        &self,
        masked: bool,
        packed: bool,
        visible: bool,
        local: bool,
        double_sided: bool,
        mirrored: bool,
    ) -> &wgpu::RenderPipeline {
        let p = self
            .pipelines
            .wind
            .as_ref()
            .expect("真实Wind程序先联合准入");
        let family = if local {
            if visible {
                &p.visible_local
            } else {
                &p.local
            }
        } else if visible {
            &p.visible_shadow
        } else {
            &p.shadow
        };
        let family = family.as_ref().expect("本次真实shadow Wind route已准入");
        let selection = if packed {
            debug_assert!(!masked);
            family
                .packed
                .as_ref()
                .expect("紧凑位置投影与原光栅联合准入")
        } else {
            &family.regular[usize::from(masked)]
        };
        selection.get(double_sided, mirrored)
    }
    pub(in crate::canvas_wgpu::scene) fn wind_edge_pipeline(
        &self,
        wind: bool,
        visible: bool,
        highlight: bool,
    ) -> &wgpu::RenderPipeline {
        if wind {
            let p = self.pipelines.wind.as_ref().expect("Wind edge准备");
            &(if visible {
                p.visible_edges.as_ref().unwrap()
            } else {
                p.edges.as_ref().unwrap()
            })[usize::from(highlight)]
        } else if visible {
            let p = self.pipelines.visible.as_ref().unwrap();
            if highlight {
                &p.highlight_edges
            } else {
                &p.edges
            }
        } else if highlight {
            &self.pipelines.highlight_edges
        } else {
            &self.pipelines.edges
        }
    }
}
