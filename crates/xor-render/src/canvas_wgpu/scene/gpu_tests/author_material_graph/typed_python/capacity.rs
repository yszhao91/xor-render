//! 同一Renderer目录容量基线；固定布局、真实三前端、Control/Wind及独立内建参照。
use super::*;
mod budget;
mod defaults;
mod fixture;
mod life_support;
mod lifecycle;
mod measure;
mod programs;
mod raster;
mod surface_ir;

#[test]
#[ignore = "实际GPU：16/17/24/64同场容量、15到16增量、双实例路由与Main/AOV"]
fn typed_python_gpu_capacity_same_renderer_records_visible_program_costs() {
    let count = std::env::var("XOR_XSL_CAPACITY_COUNT").map_or(16, |s| s.parse().unwrap());
    assert!([16, 17, 24, 64].contains(&count));
    for attributes in [false, true] {
        measure::run(count, attributes);
    }
}
