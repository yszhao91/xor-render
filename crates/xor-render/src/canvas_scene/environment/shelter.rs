//! 世界空间天气遮蔽。序列化仅保作者，冷构造一次共享索引。
use serde::{Deserialize, Serialize};
use std::sync::Arc;
mod index;
mod listener;
mod shape;
mod transfer;
pub use transfer::CanvasDiffuseTransfer;
#[cfg(test)]
mod tests;
pub use listener::CanvasWeatherExposure;
pub use shape::{CanvasShelterShape, CanvasShelterVolume, CanvasWeatherPortal};
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "Source", deny_unknown_fields)]
pub struct CanvasWeatherShelter {
    volumes: Vec<CanvasShelterVolume>,
    portals: Vec<CanvasWeatherPortal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diffuse_transfer: Option<Arc<CanvasDiffuseTransfer>>,
    #[serde(skip)]
    index: index::ShelterIndex,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    #[serde(default)]
    volumes: Vec<CanvasShelterVolume>,
    #[serde(default)]
    portals: Vec<CanvasWeatherPortal>,
    #[serde(default)]
    diffuse_transfer: Option<Arc<CanvasDiffuseTransfer>>,
}
impl TryFrom<Source> for CanvasWeatherShelter {
    type Error = &'static str;
    fn try_from(v: Source) -> Result<Self, Self::Error> {
        Ok(Self::new(v.volumes, v.portals)?.with_diffuse_transfer(v.diffuse_transfer))
    }
}
impl PartialEq for CanvasWeatherShelter {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.volumes == other.volumes
                && self.portals == other.portals
                && self.diffuse_transfer == other.diffuse_transfer)
    }
}
impl CanvasWeatherShelter {
    pub fn new(
        volumes: Vec<CanvasShelterVolume>,
        portals: Vec<CanvasWeatherPortal>,
    ) -> Result<Self, &'static str> {
        let mut ids = std::collections::HashSet::new();
        if portals.iter().any(|p| !ids.insert(p.id.as_str())) {
            return Err("天气门窗稳定身份有重复");
        }
        let index = index::ShelterIndex::build(&volumes, &portals)?;
        Ok(Self {
            volumes,
            portals,
            diffuse_transfer: None,
            index,
        })
    }
    /// 可独立添加静态传递表。共享天气资源寿命，不加入降水或听者索引。
    pub fn with_diffuse_transfer(mut self, grid: Option<Arc<CanvasDiffuseTransfer>>) -> Self {
        self.diffuse_transfer = grid;
        self
    }
    pub fn diffuse_transfer(&self) -> Option<&CanvasDiffuseTransfer> {
        self.diffuse_transfer.as_deref()
    }
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn weather_nodes(&self) -> &[index::RegionNode] {
        self.index.weather_nodes()
    }
    pub fn blocking_volume_count(&self) -> usize {
        self.index.count
    }
    /// 影响降水或天空间接光的区域数，同时影响两者的区域只计一次。
    pub fn surface_volume_count(&self) -> usize {
        self.index.surface_count
    }
    pub(crate) fn has_sky_occlusion(&self) -> bool {
        self.index.has_sky
    }
    /// 查询世界米制受光点；相交体各按局部过渡带插值后相乘。
    pub fn sky_visibility_at(&self, world_m: [f64; 3]) -> f32 {
        let mut visibility = 1.;
        if self.has_sky_occlusion() {
            self.index.visit_weather(world_m, |id| {
                let volume = &self.volumes[id];
                if volume.sky_visibility < 1. {
                    visibility *= volume.exposure_at(world_m, volume.sky_visibility);
                }
                visibility > 0.
            });
        }
        visibility
    }
    pub fn volumes(&self) -> &[CanvasShelterVolume] {
        &self.volumes
    }
    pub fn portals(&self) -> &[CanvasWeatherPortal] {
        &self.portals
    }
    pub fn precipitation_exposure_at(&self, world_m: [f64; 3]) -> f32 {
        let mut exposure = 1.0_f32;
        self.index.visit_weather(world_m, |id| {
            if let Some(volume) = self.volumes.get(id).filter(|v| v.blocks_weather) {
                exposure *= volume.exposure_at(world_m, 0.);
            }
            exposure > 0.
        });
        exposure
    }
}
