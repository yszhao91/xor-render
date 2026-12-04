//! 纯容量/真实Naga/原收费合同集中一次；不把CPU参考当GPU执行证据。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::{light_clusters::ClusterPlan, pipeline},
};
use crate::production::{
    CompiledProductionGraph, ProductionPass, ProductionRendererConfig, SpecularAaMode,
};

fn validate(source: &str) -> wgpu::naga::Module {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    module
}

#[test]
fn e76_directory_checked_layout_actual_shader_families_and_joint_ranges_contract() {
    let limits = wgpu::Limits::default();
    for count in [31, 32] {
        let baseline = ClusterPlan::new_depth(&limits, 64, 64, count, u64::MAX, true).unwrap();
        assert!(DirectoryLayout::new(&limits, baseline).is_err());
    }
    for count in [33, 1024, 1025, 4096] {
        let baseline = ClusterPlan::new_depth(&limits, 65, 63, count, u64::MAX, true).unwrap();
        let d = DirectoryLayout::new(&limits, baseline).unwrap();
        let words = u64::from(count.div_ceil(32));
        assert_eq!(d.cells, 3 * 2 * 32);
        assert_eq!(d.header_first as u64, (6 + 32) * words);
        assert_eq!(
            d.mask_bytes,
            (6 + 32) * words * 4 + 192 * 16 + 192 * words.min(4) * 4
        );
        assert_eq!(d.levels[0].count, 192);
        assert_eq!(d.level_count, 2);
        assert_eq!(d.uniform_bytes, 4 * u64::from(d.uniform_stride));
        let mut constrained = limits.clone();
        constrained.max_buffer_size = d.mask_bytes - 1;
        assert!(DirectoryLayout::new(&constrained, baseline).is_err());
        constrained = limits.clone();
        constrained.max_compute_workgroup_storage_size = 255;
        assert!(DirectoryLayout::new(&constrained, baseline).is_err());
        constrained = limits.clone();
        constrained.max_dynamic_uniform_buffers_per_pipeline_layout = 0;
        assert!(DirectoryLayout::new(&constrained, baseline).is_err());
        constrained = limits.clone();
        constrained.max_compute_workgroups_per_dimension = 1;
        assert!(DirectoryLayout::new(&constrained, baseline).is_err());
        let bytes = d.added_bytes(baseline).unwrap();
        let (budget, old) =
            ResourceBudget::with_initial(bytes + baseline.resident_bytes, baseline.resident_bytes);
        assert!(budget.reserve(bytes + 1).is_err());
        let mut admitted = budget.reserve(bytes).unwrap();
        let scratch = admitted.lease(d.scratch_bytes).unwrap();
        let slab = admitted.lease(d.uniform_bytes).unwrap();
        drop(admitted);
        let observer = scratch.clone();
        drop(scratch);
        drop(slab);
        assert_eq!(
            budget.used_bytes(),
            baseline.resident_bytes + d.scratch_bytes
        );
        drop((observer, old));
        assert_eq!(budget.used_bytes(), 0);
    }
    let shader = validate(&super::program::source());
    assert_eq!(shader.entry_points.len(), 4);
    assert_eq!(std::mem::size_of::<DirectoryParams>(), 64);
    let (_, ty) = shader
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("DirectoryParams"))
        .unwrap();
    assert!(matches!(
        ty.inner,
        wgpu::naga::TypeInner::Struct { span: 64, .. }
    ));
    for quality in [
        SpecularAaMode::Disabled,
        SpecularAaMode::GeometricAndTexture,
    ] {
        for coat in [false, true] {
            let actual = if coat {
                pipeline::shader_source_with_clearcoat(true, true, false, quality)
            } else {
                pipeline::shader_source_with_material_quality(true, true, false, quality)
            };
            validate(&actual);
            assert!(actual.contains("scene.cluster_grid.w == 2u"));
            assert!(actual.contains("countTrailingZeros(bits)"));
        }
    }
    super::tests_graph::ranges(&limits);
    let config = ProductionRendererConfig {
        gpu_local_light_depth: true,
        ..Default::default()
    };
    let disabled = CompiledProductionGraph::compile(config).unwrap();
    assert!(
        !disabled
            .passes()
            .contains(&ProductionPass::LocalLightClusterCount)
    );
}
