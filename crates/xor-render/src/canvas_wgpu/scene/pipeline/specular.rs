//! 两张作者高光贴图的有限可选族；标量扩展沿原四族，不增加默认资源需求。
mod limits;
mod preparation;
use super::{TransparentPipelines, raster::SurfacePipelines};
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::canvas_wgpu) struct SpecularDemand {
    pub base: bool,
    pub base_blend: bool,
    pub coated: bool,
    pub coated_blend: bool,
}
impl SpecularDemand {
    pub(in crate::canvas_wgpu) fn gated(self, enabled: bool) -> Self {
        if enabled { self } else { Self::default() }
    }
}
pub(in crate::canvas_wgpu::scene) struct SpecularStage {
    families: [Option<FamilyStage>; 2],
    visible: bool,
    legacy: bool,
}
struct FamilyStage {
    family: bool,
    blend: bool,
    coated: bool,
}
pub(in crate::canvas_wgpu::scene) struct SpecularCandidate(
    [Option<super::coating::CoatingCandidate>; 2],
);
impl SpecularStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        self.families
            .iter()
            .flatten()
            .map(|f| u32::from(f.family) * (1 + u32::from(self.visible)) + u32::from(f.blend))
            .sum::<u32>()
            * if self.legacy { 8 } else { 4 }
    }
}
impl super::ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn specular_layouts(
        &self,
    ) -> [Option<&wgpu::BindGroupLayout>; 2] {
        self.specular
            .each_ref()
            .map(|f| f.as_ref().map(|f| &f.material_layout))
    }
    pub(in crate::canvas_wgpu::scene) fn specular_pipeline_count(&self) -> u32 {
        self.specular
            .iter()
            .flatten()
            .map(|f| 1 + u32::from(f.visible.is_some()) + u32::from(f.transparent.is_some()))
            .sum::<u32>()
            * if self.environment_flavor == super::EnvironmentPipelineFlavor::LegacyModes {
                8
            } else {
                4
            }
    }
    pub(in crate::canvas_wgpu::scene) fn publish_specular(
        &mut self,
        candidate: Option<SpecularCandidate>,
    ) {
        if let Some(candidate) = candidate {
            for (slot, part) in self.specular.iter_mut().zip(candidate.0) {
                match part {
                    Some(super::coating::CoatingCandidate::Family(f)) => {
                        assert!(slot.is_none());
                        *slot = Some(f);
                    }
                    Some(super::coating::CoatingCandidate::Blend(p)) => {
                        let f = slot.as_mut().unwrap();
                        assert!(f.transparent.is_none());
                        f.transparent = Some(p);
                    }
                    None => {}
                }
            }
        }
    }
    pub(super) fn specular_surface(&self, coated: bool, visible: bool) -> &SurfacePipelines {
        let f = self.specular[usize::from(coated)]
            .as_ref()
            .expect("两图族已联合准入");
        f.visible.as_ref().filter(|_| visible).unwrap_or(&f.surface)
    }
    pub(super) fn specular_transparent(&self, coated: bool) -> &TransparentPipelines {
        self.specular[usize::from(coated)]
            .as_ref()
            .and_then(|f| f.transparent.as_ref())
            .expect("两图Blend族已联合准入")
    }
}
