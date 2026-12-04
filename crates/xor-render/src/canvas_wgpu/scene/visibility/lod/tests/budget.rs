//! 不创建设备的全活版本计划合同；对应实际descriptor容量在GPU合同交叉核对。
use super::{fixture, plan};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::ResourceBudget,
    scene::visibility::lod::{LodCatalogInput, LodResourcePlan},
};

fn build(budget: &ResourceBudget) -> Result<LodResourcePlan, CanvasRenderError> {
    let (sources, errors, bins) = fixture();
    LodResourcePlan::new(
        &wgpu::Limits::default(),
        LodCatalogInput {
            terrain_choices: &[],
            sources: &sources,
            errors: &errors,
            bins: &bins,
            pages: &[crate::canvas_wgpu::scene::mesh::GeometryPageExtent {
                vertices: 3,
                indices: 160,
            }],
        },
        budget,
    )
}

#[test]
fn directory_plan_charges_all_eleven_descriptors_and_rejected_peak_is_unchanged() {
    let (sources, errors, bins) = fixture();
    let bytes = plan(&sources, &errors, &bins).unwrap().capacity_bytes;
    let budget = ResourceBudget::with_initial(bytes * 2 - 1, 0).0;
    let old = build(&budget).unwrap();
    assert_eq!(
        old.leases.each_ref().map(|lease| lease.bytes()),
        old.layout.sizes
    );
    assert_eq!(budget.used_bytes(), bytes);
    assert!(
        matches!(build(&budget), Err(CanvasRenderError::GpuResourceBudgetExceeded {
        requested_bytes, reserved_bytes, max_bytes, ..
    }) if requested_bytes == bytes && reserved_bytes == bytes && max_bytes == bytes * 2 - 1)
    );
    assert_eq!(budget.used_bytes(), bytes);
    drop(old);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn cancelled_future_directory_and_individual_alias_refund_exactly() {
    let bytes = build(&ResourceBudget::with_initial(u64::MAX, 0).0)
        .unwrap()
        .capacity_bytes;
    let budget = ResourceBudget::with_initial(bytes * 2, 0).0;
    let old = build(&budget).unwrap();
    let future = build(&budget).unwrap();
    assert_eq!(budget.used_bytes(), bytes * 2);
    drop(future); // 暂存/视图计划拒绝与取消退出都沿同一Drop合同退款。
    assert_eq!(budget.used_bytes(), bytes);
    let bases = old.leases[6].clone();
    let base_bytes = bases.bytes();
    drop(old);
    assert_eq!(budget.used_bytes(), base_bytes);
    drop(bases);
    assert_eq!(budget.used_bytes(), 0);
}
