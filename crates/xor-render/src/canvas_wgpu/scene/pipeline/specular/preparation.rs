//! 配方与真实创建分离：两组族和Blend进入一次checked编译、一次原程序账本准入。
use super::super::coating::{CoatingCandidate, CoatingPipelines};
use super::super::{
    EnvironmentPipelineFlavor, ScenePipelines, TransparentPipelines, raster::SurfacePipelines,
};
use super::{FamilyStage, SpecularCandidate, SpecularDemand, SpecularStage};
use crate::canvas_wgpu::CanvasRenderError;
impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn stage_specular(
        &self,
        device: &wgpu::Device,
        demand: SpecularDemand,
    ) -> Result<Option<SpecularStage>, CanvasRenderError> {
        let mut families = [None, None];
        for (i, (required, blend)) in [
            (demand.base, demand.base_blend),
            (demand.coated, demand.coated_blend),
        ]
        .into_iter()
        .enumerate()
        {
            if !required {
                continue;
            }
            let family = self.specular[i].is_none();
            let blend = blend
                && self.specular[i]
                    .as_ref()
                    .is_none_or(|f| f.transparent.is_none());
            if !family && !blend {
                continue;
            }
            self.validate_specular_limits(device, i == 1)?;
            families[i] = Some(FamilyStage {
                family,
                blend,
                coated: i == 1,
            });
        }
        if families.iter().all(Option::is_none) {
            return Ok(None);
        }
        Ok(Some(SpecularStage {
            families,
            visible: self.visible.is_some(),
            legacy: self.environment_flavor == EnvironmentPipelineFlavor::LegacyModes,
        }))
    }
}
impl SpecularStage {
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> SpecularCandidate {
        SpecularCandidate(
            self.families
                .map(|f| f.map(|f| prepare_family(device, p, f, self.visible, self.legacy))),
        )
    }
}
fn prepare_family(
    device: &wgpu::Device,
    p: &ScenePipelines,
    f: FamilyStage,
    visible: bool,
    legacy: bool,
) -> CoatingCandidate {
    if !f.family {
        let c = p.specular[usize::from(f.coated)].as_ref().unwrap();
        let layout = super::super::bindings::layout(
            device,
            "Xor 涂层Blend布局",
            &[&p.uniform_layout, &c.material_layout, &p.lighting_layout],
        );
        return CoatingCandidate::Blend(TransparentPipelines::new(
            device,
            &c.shader,
            &layout,
            legacy,
            p.surface_sample_count(),
        ));
    }
    let source = super::super::source::shader_source_with_specular(
        p.storage_instances,
        !legacy,
        p.shadow_cascades,
        p.material_quality,
        f.coated,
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
    let material_layout = super::super::bindings::specular_material_layout(
        device,
        p.material_quality == crate::production::SpecularAaMode::GeometricAndTexture,
        f.coated,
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
        legacy,
        p.surface_sample_count(),
    );
    let visible = visible.then(|| {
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
            legacy,
            p.surface_sample_count(),
        )
    });
    let transparent = f.blend.then(|| {
        TransparentPipelines::new(device, &shader, &layout, legacy, p.surface_sample_count())
    });
    CoatingCandidate::Family(CoatingPipelines {
        shader,
        material_layout,
        surface,
        visible,
        transparent,
    })
}
