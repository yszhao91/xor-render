use super::*;

#[test]
fn actual_seven_descriptors_use_physical_command_scan_and_device_alignment() {
    let catalog = DrawCountCatalog::build(&shared_routes(), 7, 3).unwrap();
    let mut limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 16,
        ..Default::default()
    };
    let layout = DrawCountLayout::new(&limits, &catalog).unwrap();
    assert_eq!(std::mem::size_of::<DrawCountParams>(), 112);
    assert_eq!(std::mem::size_of::<DrawCountScanStage>(), 16);
    assert_eq!(layout.sizes, [96, 64, 48, 3840, 256, 1792, 16]);
    assert_eq!(layout.capacity_bytes, 6112);
    assert_eq!(layout.source_args_bytes, 4480);
    assert_eq!(layout.stage_count, 1);
    limits.min_uniform_buffer_offset_alignment = 256;
    let aligned = DrawCountLayout::new(&limits, &catalog).unwrap();
    assert_eq!(aligned.capacity_bytes, 8656);
    assert_eq!(aligned.sizes[5..], [4096, 256]);
    // 原Args和新的packed都是真正whole binding，不以只有几个活动draw放宽descriptor。
    limits.max_storage_buffer_binding_size = 4479;
    assert!(DrawCountLayout::new(&limits, &catalog).is_err());
    limits.max_storage_buffer_binding_size = 4480;
    limits.max_dynamic_uniform_buffers_per_pipeline_layout = 1;
    assert!(DrawCountLayout::new(&limits, &catalog).is_err());
    limits.max_dynamic_uniform_buffers_per_pipeline_layout = 2;
    limits.max_compute_workgroup_storage_size = 255;
    assert!(DrawCountLayout::new(&limits, &catalog).is_err());
    limits.max_compute_workgroup_storage_size = 256;
    limits.min_uniform_buffer_offset_alignment = 3;
    assert!(DrawCountLayout::new(&limits, &catalog).is_err());
}

#[test]
fn page_alias_commands_have_their_own_scan_and_all_views_index_bounds() {
    let routes = RouteRuns {
        surface: vec![run(0..129, 0, 0)],
        edges: vec![run(0..129, 0, 0)],
        ..Default::default()
    };
    let catalog = DrawCountCatalog::build(&routes, 129, 129).unwrap();
    let layout = DrawCountLayout::new(&wgpu::Limits::default(), &catalog).unwrap();
    assert_eq!(catalog.command_count, 258);
    assert_eq!(layout.scan.levels[0], [0, 258, 0, 0]);
    assert_eq!(layout.scan.levels[1], [258, 5, 0, 0]);
    assert_eq!(layout.sizes[2], 263 * 4);
    assert_eq!(layout.stage_count, 2);
    let limited = wgpu::Limits {
        max_compute_workgroups_per_dimension: 1,
        ..Default::default()
    };
    assert!(DrawCountLayout::new(&limited, &catalog).is_err());
    // 不分配巨大Entry来验证扫描offset的上界；Shape是无分配的生产前置。
    let shape = super::super::catalog::CatalogShape {
        bins: 1,
        max_count: 2,
        commands: u32::MAX / 16 + 1,
        runs: 1,
        chunks: 1,
    };
    assert!(DrawCountLayout::from_shape(&wgpu::Limits::default(), shape).is_err());
}
