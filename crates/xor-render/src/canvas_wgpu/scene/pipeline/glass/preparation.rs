//! recipe纯预检与真实PSO创建分离；失败不发布任何半代资源。
use super::super::{EnvironmentPipelineFlavor, ScenePipelines, bindings::layout};
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn stage_glass(
        &self,
        device: &wgpu::Device,
        demand: GlassDemand,
    ) -> Result<Option<GlassStage>, CanvasRenderError> {
        let mut new = [false; 4];
        let mut blend = [false; 4];
        for i in 0..4 {
            if !demand.families[i] {
                continue;
            }
            self.validate_glass_limits(device, i & 1 != 0, i & 2 != 0)?;
            new[i] = self.glass[i].is_none();
            blend[i] = demand.blend[i]
                && self.glass[i]
                    .as_ref()
                    .is_none_or(|f| f.transparent.is_none());
        }
        Ok(
            (new.iter().chain(blend.iter()).any(|v| *v)).then_some(GlassStage {
                new,
                blend,
                legacy: self.environment_flavor == EnvironmentPipelineFlavor::LegacyModes,
            }),
        )
    }
}
impl GlassStage {
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> GlassCandidate {
        GlassCandidate(std::array::from_fn(|i| {
            if !self.new[i] && !self.blend[i] {
                return None;
            }
            if !self.new[i] {
                let f = p.glass[i].as_ref().unwrap();
                let pipeline = layout(
                    device,
                    "Xor 玻璃Blend layout",
                    &[
                        &p.uniform_layout,
                        &f.material_layout,
                        &p.lighting_layout,
                        &f.background_layout,
                    ],
                );
                return Some(FamilyCandidate::Blend(TransparentPipelines::new(
                    device,
                    &f.shader,
                    &pipeline,
                    self.legacy,
                    p.surface_sample_count(),
                )));
            }
            let source = super::super::source_glass::compose(
                p.storage_instances,
                !self.legacy,
                p.shadow_cascades,
                p.material_quality,
                i & 1 != 0,
                i & 2 != 0,
            );
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Xor actual screen transmission"),
                source: wgpu::ShaderSource::Wgsl(
                    crate::canvas_wgpu::scene::pipeline::sampled_pbr::source(
                        device,
                        &crate::canvas_wgpu::scene::fog::source::finalize(&source),
                        p.scene_msaa,
                    )
                    .into(),
                ),
            });
            let material_layout = bindings::material_layout(
                device,
                p.material_quality == crate::production::SpecularAaMode::GeometricAndTexture,
                i & 1 != 0,
                i & 2 != 0,
            );
            let background_layout = bindings::background_layout(device);
            let pipeline = layout(
                device,
                "Xor 玻璃 four groups",
                &[
                    &p.uniform_layout,
                    &material_layout,
                    &p.lighting_layout,
                    &background_layout,
                ],
            );
            let surface = SurfacePipelines::new(
                device,
                &shader,
                &pipeline,
                false,
                self.legacy,
                p.surface_sample_count(),
            );
            let transparent = self.blend[i].then(|| {
                TransparentPipelines::new(
                    device,
                    &shader,
                    &pipeline,
                    self.legacy,
                    p.surface_sample_count(),
                )
            });
            Some(FamilyCandidate::Family(GlassFamily {
                shader,
                material_layout,
                background_layout,
                surface,
                transparent,
            }))
        }))
    }
}
