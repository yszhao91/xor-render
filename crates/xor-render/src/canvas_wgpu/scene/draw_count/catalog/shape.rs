//! 先无分配计算实际M/R/chunk数量，再验证GPU布局和额度，避免巨大Entry先分配后拒绝。
use super::{routes::matching_surface, validation};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        MAX_VIEWPORTS,
        mesh::{IndirectRun, RouteRuns},
    },
};

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene::draw_count) struct CatalogShape {
    pub(in crate::canvas_wgpu::scene::draw_count) bins: u32,
    pub(in crate::canvas_wgpu::scene::draw_count) max_count: u32,
    pub(in crate::canvas_wgpu::scene::draw_count) commands: u32,
    pub(in crate::canvas_wgpu::scene::draw_count) runs: u32,
    pub(in crate::canvas_wgpu::scene::draw_count) chunks: u32,
}

impl CatalogShape {
    pub(in crate::canvas_wgpu::scene::draw_count) fn inspect(
        routes: &RouteRuns,
        bins: u32,
        max_count: u32,
    ) -> Result<Self, CanvasRenderError> {
        if max_count < 2 {
            return Err(validation::invalid("实际设备draw-count分段上限必须至少为2"));
        }
        if u64::from(bins) * 2 * MAX_VIEWPORTS as u64 > u64::from(u32::MAX) {
            return Err(validation::overflow());
        }
        for route in [&routes.surface, &routes.wireframe_surface, &routes.edges] {
            validation::validate(route, bins)?;
        }
        let mut shape = Self {
            bins,
            max_count,
            commands: 0,
            runs: 0,
            chunks: 0,
        };
        for run in routes.surface.iter().chain(&routes.edges) {
            shape.add(run)?;
        }
        let mut cursor = 0;
        for wire in &routes.wireframe_surface {
            if matching_surface(&routes.surface, wire, &mut cursor).is_none() {
                shape.add(wire)?;
            }
        }
        Ok(shape)
    }

    fn add(&mut self, run: &IndirectRun) -> Result<(), CanvasRenderError> {
        let len = run.bins.end - run.bins.start;
        let full = len / self.max_count;
        let tail = len % self.max_count;
        let packed = full
            .checked_add(u32::from(tail >= 2))
            .ok_or_else(validation::overflow)?;
        let commands = full
            .checked_mul(self.max_count)
            .and_then(|value| value.checked_add(if tail >= 2 { tail } else { 0 }))
            .ok_or_else(validation::overflow)?;
        self.commands = self
            .commands
            .checked_add(commands)
            .ok_or_else(validation::overflow)?;
        self.runs = self
            .runs
            .checked_add(packed)
            .ok_or_else(validation::overflow)?;
        self.chunks = self
            .chunks
            .checked_add(full)
            .and_then(|value| value.checked_add(u32::from(tail != 0)))
            .ok_or_else(validation::overflow)?;
        Ok(())
    }
}
