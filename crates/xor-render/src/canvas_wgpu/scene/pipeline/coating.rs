//! 四种固定材质族中的涂层程序；只按本次真实未来消费者惰性准入。
mod limits;
mod preparation;
use super::{TransparentPipelines, raster::SurfacePipelines};
#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct CoatingPipelines {
    pub(super) shader: wgpu::ShaderModule,
    pub(super) material_layout: wgpu::BindGroupLayout,
    pub(super) surface: SurfacePipelines,
    pub(super) visible: Option<SurfacePipelines>,
    pub(super) transparent: Option<TransparentPipelines>,
}
// 冷准备时只持有一个有限候选；Web句柄更大，不为此增加堆分配及发布时的解箱。
#[cfg_attr(
    target_arch = "wasm32",
    allow(
        clippy::large_enum_variant,
        reason = "固定大小的冷候选，不在热路径数组中存储"
    )
)]
pub(in crate::canvas_wgpu::scene) enum CoatingCandidate {
    Family(CoatingPipelines),
    Blend(TransparentPipelines),
}
pub(in crate::canvas_wgpu::scene) struct CoatingStage {
    family: bool,
    blend: bool,
    visible: bool,
    legacy: bool,
}
impl CoatingStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        (u32::from(self.family) * (1 + u32::from(self.visible)) + u32::from(self.blend))
            * if self.legacy { 8 } else { 4 }
    }
}
impl super::ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn coating_layout(&self) -> Option<&wgpu::BindGroupLayout> {
        self.coating.as_ref().map(|c| &c.material_layout)
    }
    pub(in crate::canvas_wgpu::scene) fn coating_pipeline_count(&self) -> u32 {
        self.coating.as_ref().map_or(0, |c| {
            (1 + u32::from(c.visible.is_some()) + u32::from(c.transparent.is_some()))
                * if self.environment_flavor == super::EnvironmentPipelineFlavor::LegacyModes {
                    8
                } else {
                    4
                }
        })
    }
    pub(in crate::canvas_wgpu::scene) fn surface_for(
        &self,
        coated: bool,
        specular: bool,
        visible: bool,
    ) -> &SurfacePipelines {
        if specular {
            return self.specular_surface(coated, visible);
        }
        if coated {
            let c = self.coating.as_ref().expect("涂层族已准入");
            c.visible.as_ref().filter(|_| visible).unwrap_or(&c.surface)
        } else {
            self.visible
                .as_ref()
                .filter(|_| visible)
                .map_or(&self.surface, |v| {
                    v.surface
                        .as_ref()
                        .expect("实际Visible surface须先同批准备并发布")
                })
        }
    }
    pub(in crate::canvas_wgpu::scene) fn transparent_for(
        &self,
        coated: bool,
        specular: bool,
    ) -> &TransparentPipelines {
        if specular {
            return self.specular_transparent(coated);
        }
        if coated {
            self.coating.as_ref().and_then(|c| c.transparent.as_ref())
        } else {
            self.transparent.as_ref()
        }
        .expect("真实透明族已准入")
    }
    pub(in crate::canvas_wgpu::scene) fn publish_coating(
        &mut self,
        candidate: Option<CoatingCandidate>,
    ) {
        match candidate {
            Some(CoatingCandidate::Family(c)) => {
                assert!(self.coating.is_none());
                self.coating = Some(c)
            }
            Some(CoatingCandidate::Blend(p)) => {
                let c = self.coating.as_mut().unwrap();
                assert!(c.transparent.is_none());
                c.transparent = Some(p)
            }
            None => {}
        }
    }
}
