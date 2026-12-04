//! 冷目录、实际descriptor和原账户回滚的合并CPU合同；不冒充GPU压缩/消费证据。
mod budget;
mod catalog;
mod layout;

use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::mesh::{GeometryPageSlot, IndirectRun, RouteRuns},
};
use std::ops::Range;

fn run(bins: Range<u32>, page: u32, base_batch: u32) -> IndirectRun {
    IndirectRun {
        bins,
        page: GeometryPageSlot(page),
        base_batch,
    }
}

fn shared_routes() -> RouteRuns {
    RouteRuns {
        surface: vec![run(0..7, 0, 0)],
        wireframe_surface: vec![run(0..7, 0, 0)],
        edges: vec![run(0..7, 0, 0)],
    }
}
