//! 有限四种玻璃资源族；只按actual coat/spec texture域创建，不按factor拆Storage。
pub(in crate::canvas_wgpu::scene::pipeline) mod bindings;
mod limits;
mod preparation;
use super::{raster::SurfacePipelines, TransparentPipelines};
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::canvas_wgpu) struct GlassDemand {
    pub families: [bool; 4],
    pub blend: [bool; 4],
}
impl GlassDemand {
    pub(in crate::canvas_wgpu::scene) fn from_batches(
        batches: &[super::super::mesh::SceneBatch],
    ) -> Self {
        let mut value = Self::default();
        for b in batches.iter().filter(|b| b.material_key.glass()) {
            let i = usize::from(b.material_key.coated())
                + 2 * usize::from(b.material_key.specular_textured());
            value.families[i] = true;
            value.blend[i] |=
                b.material.surface.alpha_mode == crate::production::RenderAlphaMode::Blend;
        }
        value
    }
    pub(in crate::canvas_wgpu) fn gated(self, enabled: bool) -> Self {
        if enabled {
            self
        } else {
            Self::default()
        }
    }
}
#[cfg_attr(test, derive(Clone))]
pub(super) struct GlassFamily {
    pub(super) shader: wgpu::ShaderModule,
    pub(super) material_layout: wgpu::BindGroupLayout,
    pub(super) background_layout: wgpu::BindGroupLayout,
    pub(super) surface: SurfacePipelines,
    pub(super) transparent: Option<TransparentPipelines>,
}
pub(in crate::canvas_wgpu::scene) struct GlassStage {
    new: [bool; 4],
    blend: [bool; 4],
    legacy: bool,
}
pub(in crate::canvas_wgpu::scene) struct GlassCandidate([Option<FamilyCandidate>; 4]);
enum FamilyCandidate {
    Family(GlassFamily),
    Blend(TransparentPipelines),
}
impl GlassStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        (self.new.iter().filter(|v| **v).count() + self.blend.iter().filter(|v| **v).count()) as u32
            * if self.legacy { 8 } else { 4 }
    }
}
impl super::ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn glass_layouts(
        &self,
    ) -> [Option<&wgpu::BindGroupLayout>; 4] {
        std::array::from_fn(|index| {
            self.glass[index]
                .as_ref()
                .map(|f| &f.material_layout)
                .or_else(|| self.author_programs.resource_material_layout(index | 4))
        })
    }
    pub(in crate::canvas_wgpu::scene) fn glass_background_layout(
        &self,
        family: usize,
    ) -> &wgpu::BindGroupLayout {
        &self.glass[family]
            .as_ref()
            .expect("玻璃族已联合准入")
            .background_layout
    }
    pub(in crate::canvas_wgpu::scene) fn glass_surface(&self, family: usize) -> &SurfacePipelines {
        &self.glass[family]
            .as_ref()
            .expect("玻璃族已联合准入")
            .surface
    }
    pub(in crate::canvas_wgpu::scene) fn glass_transparent(
        &self,
        family: usize,
    ) -> &TransparentPipelines {
        self.glass[family]
            .as_ref()
            .and_then(|f| f.transparent.as_ref())
            .expect("玻璃Blend族已联合准入")
    }
    pub(in crate::canvas_wgpu::scene) fn glass_pipeline_count(&self) -> u32 {
        self.glass
            .iter()
            .flatten()
            .map(|f| 1 + u32::from(f.transparent.is_some()))
            .sum::<u32>()
            * if self.environment_flavor == super::EnvironmentPipelineFlavor::LegacyModes {
                8
            } else {
                4
            }
    }
    pub(in crate::canvas_wgpu::scene) fn publish_glass(
        &mut self,
        candidate: Option<GlassCandidate>,
    ) {
        if let Some(c) = candidate {
            for (slot, part) in self.glass.iter_mut().zip(c.0) {
                match part {
                    Some(FamilyCandidate::Family(f)) => {
                        assert!(slot.is_none());
                        *slot = Some(f);
                    }
                    Some(FamilyCandidate::Blend(p)) => slot.as_mut().unwrap().transparent = Some(p),
                    None => {}
                }
            }
        }
    }
}
