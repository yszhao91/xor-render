//! 每来源真实材质决定资格；Storage group可能合并unlit数值，不能用第一材质代替。
use super::super::LogicalLodGeometry;
use super::*;
use crate::canvas_wgpu::{
    scene::visibility::lod::{LodError, LodSource},
    CanvasRenderError,
};
use crate::production::{RenderAlphaMode, ResolvedRenderMaterial};
use geometry_family::GeometryFamily;

pub(super) struct GroupLodSources {
    geometry: Vec<GeometrySubmesh>,
    sources: Vec<LodSource>,
    terrain: Option<(crate::production::RenderTerrainGridAsset, usize, u32)>,
    owners: Vec<String>,
}

impl GroupLodSources {
    pub(super) fn new(family: &GeometryFamily, submesh: usize) -> Self {
        Self {
            geometry: family
                .levels
                .iter()
                .map(|level| level.submeshes[submesh].clone())
                .collect(),
            sources: Vec::new(),
            terrain: family
                .terrain
                .as_ref()
                .map(|(pair, starts)| (pair.clone(), submesh, starts[submesh])),
            owners: Vec::new(),
        }
    }
    pub(super) fn push(
        &mut self,
        family: &GeometryFamily,
        submesh: usize,
        material: &ResolvedRenderMaterial,
        owner: &str,
        wind: Option<crate::canvas_wgpu::scene::wind::recipe::WindRecipe>,
    ) -> Result<(), CanvasRenderError> {
        let terrain = family.terrain.as_ref();
        // 普通Mask保原真实LOD；地形首层只简化静态Opaque，风变形仍保fine。
        let eligible = family.levels.len() > 1
            && !material.surface.unlit
            && if terrain.is_some() {
                material.surface.alpha_mode == RenderAlphaMode::Opaque && wind.is_none()
            } else {
                matches!(
                    material.surface.alpha_mode,
                    RenderAlphaMode::Opaque | RenderAlphaMode::Mask
                )
            };
        let (minimum, maximum, first) = if let Some((pair, starts)) = terrain {
            let p = &pair.patches()[submesh];
            (p.minimum, p.maximum, starts[submesh])
        } else {
            (family.minimum, family.maximum, family.error_first)
        };
        let bound = crate::canvas_wgpu::scene::bounds::SceneAabb {
            minimum,
            maximum,
            occlusion_padding: None,
        };
        let bound = wind.map_or(Ok(bound), |w| {
            crate::canvas_wgpu::scene::wind::bounds::expanded(bound, w)
        })?;
        if self.terrain.is_some() {
            self.owners.push(owner.into());
        }
        // 0是旧静态，1专供地形；风误差>=1的有限f32位型不会与1相撞。
        let flag = if terrain.is_some() {
            1
        } else {
            wind.map_or(0, |w| w.error_scale().to_bits())
        };
        self.sources.push(LodSource {
            local_min: [bound.minimum[0], bound.minimum[1], bound.minimum[2], 0.0],
            local_max: [bound.maximum[0], bound.maximum[1], bound.maximum[2], 0.0],
            levels: [first, family.error_count, u32::from(eligible), flag],
        });
        Ok(())
    }
    pub(super) fn append(
        self,
        output: &mut SceneMesh,
        sources: Range<u32>,
        terrain: &mut crate::canvas_wgpu::scene::terrain::catalog::TerrainCatalogBuilder,
    ) -> Result<(), CanvasRenderError> {
        if self.sources.len() as u64 != u64::from(sources.end - sources.start) {
            return Err(geometry_family::overflow());
        }
        let base_batch =
            u32::try_from(output.batches.len()).map_err(|_| geometry_family::overflow())?;
        if let Some((pair, patch, error_first)) = &self.terrain {
            for (offset, owner) in self.owners.iter().enumerate() {
                terrain.push(
                    owner,
                    *patch,
                    sources.start + offset as u32,
                    pair,
                    *error_first,
                )?;
            }
        }
        output.lod.sources.extend(self.sources);
        for (level, geometry) in self.geometry.into_iter().enumerate() {
            output.lod.geometry.push(LogicalLodGeometry {
                base_batch,
                level: u32::try_from(level).map_err(|_| geometry_family::overflow())?,
                sources: sources.clone(),
                indices: geometry.indices,
                edges: geometry.edge_indices,
            });
        }
        Ok(())
    }
}

pub(super) fn append_gizmo_source(output: &mut SceneMesh) -> Result<(), CanvasRenderError> {
    let base_batch =
        u32::try_from(output.batches.len() - 1).map_err(|_| geometry_family::overflow())?;
    let batch = &output.batches[base_batch as usize];
    if output.lod.errors.is_empty() {
        output.lod.errors.push(LodError { value: [0.0; 4] });
    }
    output.lod.sources.push(LodSource {
        local_min: [0.0; 4],
        local_max: [0.0; 4],
        levels: [0, 1, 0, 0],
    });
    output.lod.geometry.push(LogicalLodGeometry {
        base_batch,
        level: 0,
        sources: batch.instances.clone(),
        indices: batch.indices.clone(),
        edges: batch.edge_indices.clone(),
    });
    Ok(())
}
