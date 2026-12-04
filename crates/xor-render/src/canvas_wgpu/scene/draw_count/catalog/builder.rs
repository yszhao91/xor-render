//! 相邻同page run按真实设备容量切段，surface/edge原序及raw尾全部保留。
use super::{
    CatalogShape, DrawCountCatalog, DrawCountChunk, allocation, routes::matching_surface,
    validation,
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::mesh::{IndirectRun, RouteRuns},
};
use std::{ops::Range, sync::Arc};

impl DrawCountCatalog {
    /// CPU冷目录工具入口；生产准入先无分配inspect/layout/reserve，再调用from_shape。
    pub(in crate::canvas_wgpu::scene) fn build(
        routes: &RouteRuns,
        bins: u32,
        max_count: u32,
    ) -> Result<Arc<Self>, CanvasRenderError> {
        Self::from_shape(routes, CatalogShape::inspect(routes, bins, max_count)?)
    }

    pub(in crate::canvas_wgpu::scene::draw_count) fn from_shape(
        source: &RouteRuns,
        shape: CatalogShape,
    ) -> Result<Arc<Self>, CanvasRenderError> {
        let mut catalog = Self {
            bin_count: shape.bins,
            command_count: shape.commands,
            run_count: shape.runs,
            max_count: shape.max_count,
            entries: allocation::vector(shape.commands)?,
            runs: allocation::vector(shape.runs)?,
            chunks: allocation::vector(shape.chunks)?,
            routes: [
                allocation::route_vector(source.surface.len())?,
                allocation::route_vector(source.wireframe_surface.len())?,
                allocation::route_vector(source.edges.len())?,
            ],
            packed_routes: [false; 3],
        };
        for run in &source.surface {
            let span = catalog.append(run, false)?;
            catalog.routes[0].push(span);
        }
        for run in &source.edges {
            let span = catalog.append(run, true)?;
            catalog.routes[2].push(span);
        }
        let mut cursor = 0;
        for wire in &source.wireframe_surface {
            let span = if let Some(index) = matching_surface(&source.surface, wire, &mut cursor) {
                catalog.routes[0][index].clone()
            } else {
                catalog.append(wire, false)?
            };
            catalog.routes[1].push(span);
        }
        debug_assert_eq!(catalog.entries.len(), shape.commands as usize);
        debug_assert_eq!(catalog.runs.len(), shape.runs as usize);
        debug_assert_eq!(catalog.chunks.len(), shape.chunks as usize);
        for route in 0..3 {
            catalog.packed_routes[route] = catalog.routes[route].iter().any(|span| {
                catalog.chunks[span.start as usize..span.end as usize]
                    .iter()
                    .any(|chunk| chunk.packed_run.is_some())
            });
        }
        Ok(Arc::new(catalog))
    }

    fn append(&mut self, run: &IndirectRun, edges: bool) -> Result<Range<u32>, CanvasRenderError> {
        let span_start = u32::try_from(self.chunks.len()).map_err(|_| validation::overflow())?;
        let mut first = run.bins.start;
        while first < run.bins.end {
            let end = first + (run.bins.end - first).min(self.max_count);
            let packed_run = if end - first == 1 {
                None
            } else {
                let slot = u32::try_from(self.runs.len()).map_err(|_| validation::overflow())?;
                let packed_first =
                    u32::try_from(self.entries.len()).map_err(|_| validation::overflow())?;
                for bin in first..end {
                    self.entries
                        .push([bin + u32::from(edges) * self.bin_count, slot]);
                }
                let packed_end =
                    u32::try_from(self.entries.len()).map_err(|_| validation::overflow())?;
                self.runs.push([packed_first, packed_end, 0, 0]);
                Some(slot)
            };
            self.chunks.push(DrawCountChunk {
                bins: first..end,
                packed_run,
            });
            first = end;
        }
        let span_end = u32::try_from(self.chunks.len()).map_err(|_| validation::overflow())?;
        Ok(span_start..span_end)
    }
}
