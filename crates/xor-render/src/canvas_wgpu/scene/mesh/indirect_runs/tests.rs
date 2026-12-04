//! 冷目录的绑定兼容、原顺序与真实实例Delta合同；测试不代替GPU/性能验收。
mod compatibility;
mod delta;
mod ordering;
mod pages;
mod patch_clip;
mod shadows;

use super::{IndirectBatchRuns, IndirectRun};
use crate::canvas_wgpu::scene::{
    materials::MaterialBindingKey,
    mesh::{GeometryDrawAddress, GeometryPageSlot, SceneBatch, SceneMesh, ScenePhysicalBin},
};
use crate::production::{RenderMaterialSurface, ResolvedRenderMaterial};
use std::ops::Range;

fn batch(texture: &str, storage: bool) -> SceneBatch {
    let mut material = ResolvedRenderMaterial::inline("fixture", RenderMaterialSurface::default());
    material.textures.base_color = Some(texture.to_owned());
    SceneBatch {
        primitive: Default::default(),
        terrain_patch_bounds: None,
        wind_recipe: None,
        volume_transform: None,
        draw_domain: Default::default(),
        indices: 0..3,
        edge_indices: 0..2,
        owner_edge_depth: false,
        instances: 0..1,
        material_key: MaterialBindingKey::new(&material, storage),
        material,
        casts_shadow: true,
        hlod_proxy: false,
        mirrored: false,
        double_sided: false,
        always_shaded: false,
    }
}

fn mesh(batches: Vec<SceneBatch>) -> SceneMesh {
    let base_bins = batches
        .iter()
        .enumerate()
        .map(|(owner, batch)| ScenePhysicalBin {
            base_batch: owner as u32,
            geometry: GeometryDrawAddress {
                page: GeometryPageSlot(0),
                triangles: batch.indices.clone(),
                edges: batch.edge_indices.clone(),
            },
        })
        .collect();
    let base_fragments = (0..batches.len() as u32).map(|i| i..i + 1).collect();
    SceneMesh {
        batches,
        base_bins,
        base_fragments,
        ..Default::default()
    }
}

fn ranges(runs: &[IndirectRun]) -> Vec<(Range<u32>, u32)> {
    runs.iter()
        .map(|run| (run.bins.clone(), run.base_batch))
        .collect()
}
