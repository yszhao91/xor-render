//! GeoMip层只是原同Actor logical draw候选，不创建patch对象或新的材质权威。
use super::{
    GeometrySlice, SceneMesh,
    geometry_family::{GeometryFamily, overflow},
};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        scene::terrain::geometry::{self, shared},
    },
    production::RenderTerrainGridAsset,
};

impl GeometryFamily {
    pub(super) fn install_terrain(
        &mut self,
        output: &mut SceneMesh,
        pair: &RenderTerrainGridAsset,
        vertex_base: u32,
        page_bytes: u64,
        limit: u64,
        cancel: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<(), CanvasRenderError> {
        let fine = self.levels[0].clone();
        let fine_words = fine
            .submeshes
            .iter()
            .map(|s| s.indices.len() + s.edge_indices.len())
            .max()
            .ok_or_else(overflow)?;
        let shared = shared::fits(pair, fine_words, page_bytes);
        let (extra, coarse_edges) = if shared {
            let (bank, edges) = shared::append_bank(output, pair, limit, cancel)?;
            let width = pair.source().width();
            let patches = pair
                .patches()
                .iter()
                .zip(&fine.submeshes)
                .map(|(patch, submesh)| {
                    let origin = patch.origin[1]
                        .checked_mul(width)
                        .and_then(|n| n.checked_add(patch.origin[0]))
                        .and_then(|n| n.checked_add(vertex_base))
                        .ok_or_else(overflow)?;
                    Ok(shared::SharedTerrainPatch {
                        origin,
                        triangles: submesh.indices.clone(),
                        edges: submesh.edge_indices.clone(),
                    })
                })
                .collect::<Result<Vec<_>, CanvasRenderError>>()?;
            let start = bank.start;
            output.terrain_grids.push(shared::SharedTerrainGrid {
                width,
                side: pair.settings().chunk_cells + 1,
                bank,
                patches,
            });
            (start, edges)
        } else {
            let start = geometry::append_indices(output, pair, vertex_base, limit, cancel)?;
            (
                start,
                geometry::append_edges(output, pair, vertex_base, limit)?,
            )
        };
        let errors = geometry::append_errors(output, pair)?;
        let count = pair.patches().first().ok_or_else(overflow)?.choices.len();
        if pair.patches().len() != fine.submeshes.len() {
            return Err(overflow());
        }
        self.levels
            .try_reserve_exact(count - 1)
            .map_err(|_| overflow())?;
        for choice in 1..count {
            crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
            let mut submeshes = fine.submeshes.clone();
            for (index, submesh) in submeshes.iter_mut().enumerate() {
                if choice >= 16 {
                    let (patch, edge_slot) = if shared {
                        (0, choice - 16)
                    } else {
                        (index, (choice - 16) * pair.patches().len() + index)
                    };
                    let range = &pair.patches()[patch].choices[choice].indices;
                    submesh.edge_indices = coarse_edges[edge_slot].clone();
                    submesh.indices = extra.checked_add(range.start).ok_or_else(overflow)?
                        ..extra.checked_add(range.end).ok_or_else(overflow)?;
                }
            }
            self.levels.push(GeometrySlice { submeshes });
        }
        self.terrain = Some((pair.clone(), errors));
        self.error_count = count as u32;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
