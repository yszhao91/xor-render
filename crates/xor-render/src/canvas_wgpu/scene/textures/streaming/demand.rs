//! 冷UV/几何度量与当前相机/作者pose分离；共享源取所有十五槽最高需求。
pub(super) mod metric;
mod projection;
mod slots;
use super::*;
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{scene::mesh::SceneMesh, views::FrameViewsPlan},
};
use std::ops::Range;

pub(in crate::canvas_wgpu) struct TextureStreamingGeometry {
    rows: Vec<DensityRow>,
}
struct DensityRow {
    key: String,
    instances: Range<u32>,
    density: f64,
    bounds: [[f64; 3]; 2],
    full: bool,
    pinned: bool,
}
#[derive(Clone, Copy)]
pub(super) struct Demand {
    pub first: u32,
    pub pinned: bool,
    pub conservative: bool,
}
impl TextureStreamingGeometry {
    /// Full/cold重建调用一次；TRS/相机变化不重复遍历三角形或解析作者mip。
    pub(in crate::canvas_wgpu::scene) fn from_mesh(
        mesh: &SceneMesh,
        sources: &SourceDirectory,
    ) -> Self {
        let mut rows = Vec::new();
        // 多层与形变UV密度尚无充分冷证明；保守Full需求不是作者非法。
        let dynamic = !mesh.dynamic_draw_bounds.is_empty()
            || mesh.lod.sources.iter().any(|source| source.levels[1] > 1)
            || !mesh.skinning.actors.is_empty();
        for batch in &mesh.batches {
            for (slot, (key, uv, sampler)) in
                slots::all(&batch.material.textures).into_iter().enumerate()
            {
                let Some(source) = key.and_then(|key| sources.get(key)) else {
                    continue;
                };
                let (density, bounds) = metric::batch(mesh, batch, uv, &source.asset);
                rows.push(DensityRow {
                    key: source.asset.key.clone(),
                    instances: batch.instances.clone(),
                    density,
                    bounds,
                    full: dynamic
                        || density <= 0.0
                        || (slot == 0
                            && batch.casts_shadow
                            && batch.material.surface.alpha_mode
                                == crate::production::RenderAlphaMode::Mask),
                    pinned: !sampler.uses_mipmaps(),
                });
            }
        }
        Self { rows }
    }
    pub(super) fn demands(
        &self,
        mesh: &SceneMesh,
        scene: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        ratio: f32,
    ) -> HashMap<String, Demand> {
        let objects = scene
            .objects
            .iter()
            .map(|o| (o.id.as_str(), o))
            .collect::<HashMap<_, _>>();
        let mut result = HashMap::new();
        for row in &self.rows {
            let mut first = u32::MAX;
            let mut conservative = row.full;
            for index in row.instances.clone() {
                let object = mesh
                    .instance_objects
                    .get(index as usize)
                    .and_then(|id| id.as_deref())
                    .and_then(|id| objects.get(id));
                let Some(object) = object else {
                    conservative = true;
                    first = 0;
                    break;
                };
                let model = crate::canvas_wgpu::object_transform(object);
                for view in views.views() {
                    let pixel_density = if row.full {
                        None
                    } else {
                        projection::texels_per_pixel(row.density, row.bounds, model, *view)
                    };
                    let f = match pixel_density {
                        Some(d) if d.is_finite() && d > 0.0 => {
                            (d / f64::from(ratio)).log2().floor().clamp(0.0, 31.0) as u32
                        }
                        _ => {
                            conservative = true;
                            0
                        }
                    };
                    first = first.min(f);
                }
            }
            let entry = result.entry(row.key.clone()).or_insert(Demand {
                first,
                pinned: false,
                conservative: false,
            });
            entry.first = entry.first.min(first);
            entry.pinned |= row.pinned;
            entry.conservative |= conservative;
        }
        result
    }
}
