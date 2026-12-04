//! 单组checked编译前只查需求与真实限制；发布以后才允许创建材质BG。
use super::super::{
    EnvironmentPipelineFlavor, ScenePipelines, TransparentPipelines, raster::SurfacePipelines,
};
use super::{CoatingCandidate, CoatingPipelines, CoatingStage};
use crate::canvas_wgpu::CanvasRenderError;
impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn stage_coating(
        &self,
        device: &wgpu::Device,
        required: bool,
        blend: bool,
    ) -> Result<Option<CoatingStage>, CanvasRenderError> {
        if !required {
            return Ok(None);
        }
        let family = self.coating.is_none();
        let blend = blend
            && self
                .coating
                .as_ref()
                .is_none_or(|c| c.transparent.is_none());
        if !family && !blend {
            return Ok(None);
        }
        self.validate_coating_limits(device)?;
        Ok(Some(CoatingStage {
            family,
            blend,
            visible: self.visible.is_some(),
            legacy: self.environment_flavor == EnvironmentPipelineFlavor::LegacyModes,
        }))
    }
}
impl CoatingStage {
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> CoatingCandidate {
        if !self.family {
            let c = p.coating.as_ref().unwrap();
            let layout = super::super::bindings::layout(
                device,
                "Xor 涂层Blend布局",
                &[&p.uniform_layout, &c.material_layout, &p.lighting_layout],
            );
            return CoatingCandidate::Blend(TransparentPipelines::new(
                device,
                &c.shader,
                &layout,
                self.legacy,
                p.surface_sample_count(),
            ));
        }
        let source = super::super::source::shader_source_with_clearcoat(
            p.storage_instances,
            !self.legacy,
            p.shadow_cascades,
            p.material_quality,
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor Coated/CoatedStats固定材质族"),
            source: wgpu::ShaderSource::Wgsl(
                crate::canvas_wgpu::scene::pipeline::sampled_pbr::source(
                    device,
                    &crate::canvas_wgpu::scene::fog::source::finalize(&source),
                    p.scene_msaa,
                )
                .into(),
            ),
        });
        let material_layout = super::super::bindings::coated_material_layout(
            device,
            p.material_quality == crate::production::SpecularAaMode::GeometricAndTexture,
        );
        let layout = super::super::bindings::layout(
            device,
            "Xor 涂层Direct布局",
            &[&p.uniform_layout, &material_layout, &p.lighting_layout],
        );
        let surface = SurfacePipelines::new(
            device,
            &shader,
            &layout,
            false,
            self.legacy,
            p.surface_sample_count(),
        );
        let visible = self.visible.then(|| {
            let draw = crate::canvas_wgpu::scene::visibility::raster::draw_layout(device);
            let layout = super::super::bindings::layout(
                device,
                "Xor 涂层Visible布局",
                &[
                    &p.uniform_layout,
                    &material_layout,
                    &p.lighting_layout,
                    &draw,
                ],
            );
            SurfacePipelines::new(
                device,
                &shader,
                &layout,
                true,
                self.legacy,
                p.surface_sample_count(),
            )
        });
        let transparent = self.blend.then(|| {
            TransparentPipelines::new(
                device,
                &shader,
                &layout,
                self.legacy,
                p.surface_sample_count(),
            )
        });
        CoatingCandidate::Family(CoatingPipelines {
            shader,
            material_layout,
            surface,
            visible,
            transparent,
        })
    }
}
