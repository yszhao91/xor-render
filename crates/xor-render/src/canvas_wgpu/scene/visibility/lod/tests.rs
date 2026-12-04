//! CPU合同只检查纯计划/精确解析输入；实际Shader/Args/Canvas质量另由root验收。
mod budget;
mod catalog;
mod history;
mod indirect;
mod limits;
mod paging;
mod reverse_near;
mod screen_reference;
mod temporal;

use super::{LodBinInput, LodCatalogInput, LodError, LodResourcePlan, LodSource};

fn fixture() -> (Vec<LodSource>, Vec<LodError>, Vec<LodBinInput>) {
    let source = LodSource {
        local_min: [-1.0, -2.0, -1.0, 0.0],
        local_max: [1.0, 2.0, 1.0, 0.0],
        levels: [0, 3, 1, 0],
    };
    let sources = vec![source; 3];
    let errors = [0.0, 0.125, 0.5]
        .map(|error| LodError {
            value: [error, 0.0, 0.0, 0.0],
        })
        .to_vec();
    let bins = (0..3)
        .map(|level| LodBinInput {
            base_batch: 0,
            level,
            sources: 0..3,
            geometry: crate::canvas_wgpu::scene::mesh::GeometryDrawAddress {
                page: crate::canvas_wgpu::scene::mesh::GeometryPageSlot(0),
                triangles: level * 30..level * 30 + 30 - level * 6,
                edges: 100 + level * 20..120 + level * 20,
            },
        })
        .collect();
    (sources, errors, bins)
}

fn plan(
    sources: &[LodSource],
    errors: &[LodError],
    bins: &[LodBinInput],
) -> Result<LodResourcePlan, crate::canvas_wgpu::CanvasRenderError> {
    LodResourcePlan::new(
        &wgpu::Limits::default(),
        LodCatalogInput {
            terrain_choices: &[],
            sources,
            errors,
            bins,
            pages: &[crate::canvas_wgpu::scene::mesh::GeometryPageExtent {
                vertices: 3,
                indices: 160,
            }],
        },
        &crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(u64::MAX, 0).0,
    )
}
