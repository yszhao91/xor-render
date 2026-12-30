//! 有限真实Main族：coat/spec/glass三个来源位、surface-layer与actualAO两模式位。
pub(super) mod bindings;
pub(in crate::canvas_wgpu::scene) use bindings::controlled_material_layout;
pub(in crate::canvas_wgpu::scene) use bindings::material_layout as surface_material_layout;
mod cluster;
mod demand;
mod limits;
pub(super) mod preparation;
mod sunlight;
mod untextured;
use super::{raster::SurfacePipelines, TransparentPipelines};
pub(in crate::canvas_wgpu::scene) use demand::raster_mask;
pub(in crate::canvas_wgpu) use demand::MainLayerDemand;
#[cfg_attr(test, derive(Clone))]
pub(super) struct MainLayerFamily {
    shader: wgpu::ShaderModule,
    depth_only: Option<wgpu::RenderPipeline>,
    sun: [Option<SurfacePipelines>; 2],
    pub material_layout: wgpu::BindGroupLayout,
    pub lighting_layout: wgpu::BindGroupLayout,
    surface: SurfacePipelines,
    visible: Option<SurfacePipelines>,
    transparent: Option<TransparentPipelines>,
}
pub(in crate::canvas_wgpu::scene) struct MainLayerStage {
    new: [bool; 512],
    blend: [bool; 512],
    visible: bool,
    legacy: bool,
    basic_slots: [u8; 2],
    basic_depth: bool,
    sun_slots: u8,
    neutral_rgb: bool,
}
pub(in crate::canvas_wgpu::scene) struct MainLayerCandidate([Option<MainLayerPart>; 512]);
enum MainLayerPart {
    Family(Box<MainLayerFamily>),
    Blend(Box<TransparentPipelines>),
    Slots(
        bool,
        Box<[Option<SurfacePipelines>; 3]>,
        Option<wgpu::RenderPipeline>,
    ),
}
pub(in crate::canvas_wgpu::scene) fn key(
    material: &super::super::materials::MaterialBindingKey,
    ao: bool,
) -> usize {
    usize::from(material.coated())
        + 2 * usize::from(material.specular_textured())
        + 4 * usize::from(material.glass())
        + 8 * usize::from(material.surface_layers())
        + 16 * usize::from(ao)
        + 128 * usize::from(material.lightmap().is_some())
        + 256 * usize::from(material.wind())
}
impl MainLayerStage {
    pub(in crate::canvas_wgpu::scene) fn pipeline_count(&self) -> u32 {
        (1..512)
            .map(|i| {
                u32::from(self.new[i]) * (1 + u32::from(self.visible && i & 4 == 0))
                    + u32::from(self.blend[i])
            })
            .sum::<u32>()
            * if self.legacy { 8 } else { 4 }
            + if self.new[0] {
                self.untextured_count()
            } else {
                0
            }
    }
}
impl super::ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn main_layer_material_layout(
        &self,
        k: usize,
    ) -> Option<&wgpu::BindGroupLayout> {
        self.main_layers
            .iter()
            .enumerate()
            .find(|(i, v)| i & 143 == k & 143 && v.is_some())
            .and_then(|(_, v)| v.as_ref())
            .map(|v| &v.material_layout)
            .or_else(|| self.author_programs.resource_material_layout(k))
    }
    pub(in crate::canvas_wgpu::scene) fn main_layer_lighting_layout(
        &self,
        mode: u8,
    ) -> Option<&wgpu::BindGroupLayout> {
        self.main_layers
            .iter()
            .enumerate()
            .find(|(i, v)| (*i & 127) >> 3 == usize::from(mode) && v.is_some())
            .and_then(|(_, v)| v.as_ref())
            .map(|v| &v.lighting_layout)
            .or_else(|| {
                self.split
                    .as_ref()
                    .filter(|_| mode == 2)
                    .map(|p| &p.lighting)
            })
    }
    pub(in crate::canvas_wgpu::scene) fn main_layer_surface(
        &self,
        k: usize,
        visible: bool,
    ) -> &SurfacePipelines {
        let f = self.main_layers[k]
            .as_ref()
            .expect("本次实际Main族已联合准入");
        f.visible.as_ref().filter(|_| visible).unwrap_or(&f.surface)
    }
    pub(in crate::canvas_wgpu::scene) fn main_layer_transparent(
        &self,
        k: usize,
    ) -> &TransparentPipelines {
        self.main_layers[k]
            .as_ref()
            .and_then(|v| v.transparent.as_ref())
            .expect("本次实际Main Blend族已联合准入")
    }
    pub(in crate::canvas_wgpu::scene) fn main_layer_pipeline_count(&self) -> u32 {
        let copies = if self.environment_flavor == super::EnvironmentPipelineFlavor::LegacyModes {
            2
        } else {
            1
        };
        self.main_layers
            .iter()
            .flatten()
            .map(|f| {
                let slots = f.surface.prepared_mask().count_ones()
                    + f.visible
                        .as_ref()
                        .map_or(0, |v| v.prepared_mask().count_ones())
                    + 4 * u32::from(f.transparent.is_some());
                copies * slots
                    + u32::from(f.depth_only.is_some())
                    + f.sun
                        .iter()
                        .flatten()
                        .map(|v| v.prepared_mask().count_ones())
                        .sum::<u32>()
            })
            .sum()
    }
}
