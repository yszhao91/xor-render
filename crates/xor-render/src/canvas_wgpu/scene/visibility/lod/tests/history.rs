//! 独立ABI/准入/安全层关系；CPU合同不能代替真实选层/取消GPU验证。
use super::super::{LodCapabilities, LodViewParams, history::LodHistoryRow, layout::LodLayout};
use super::{fixture, plan};
use wgpu::naga;

#[test]
fn actual_history_row_is_two_vec4_and_full_capacity_is_charged() {
    assert_eq!(std::mem::size_of::<LodHistoryRow>(), 32);
    assert_eq!(std::mem::offset_of!(LodHistoryRow, view), 16);
    assert_eq!(LodHistoryRow::default().owner, [0; 4]);
    let (sources, errors, bins) = fixture();
    let plan = plan(&sources, &errors, &bins).unwrap();
    assert_eq!(plan.layout.sizes[10], 3 * 16 * 32);
    assert_eq!(plan.capacity_bytes, plan.layout.sizes.iter().sum::<u64>());
    assert_eq!(
        LodLayout::new(&wgpu::Limits::default(), [0; 4], u64::MAX)
            .unwrap()
            .sizes[10],
        32
    );
}

#[test]
fn history_whole_binding_not_one_row_is_admitted_before_gpu_creation() {
    let limits = wgpu::Limits {
        // 四个 source 的历史占 2048B；三组双路 Args 占 1920B，历史才是主导边界。
        max_storage_buffer_binding_size: 2047,
        ..Default::default()
    };
    assert!(LodLayout::new(&limits, [4, 3, 3, 12], u64::MAX).is_err());
    let limits = wgpu::Limits {
        max_storage_buffer_binding_size: 2048,
        ..limits
    };
    assert!(LodLayout::new(&limits, [4, 3, 3, 12], u64::MAX).is_ok());
}

#[test]
fn uniform224_and_unchanged_count_caps_are_actual_device_preconditions() {
    let limits = wgpu::Limits {
        max_uniform_buffer_binding_size: 223,
        ..Default::default()
    };
    assert!(!LodCapabilities::from_limits(&limits, wgpu::Backend::Dx12, true).supported());
    assert!(LodLayout::new(&limits, [0; 4], u64::MAX).is_err());
    let limits = wgpu::Limits {
        max_uniform_buffer_binding_size: 224,
        ..limits
    };
    assert!(LodCapabilities::from_limits(&limits, wgpu::Backend::Vulkan, true).supported());
    let layout = LodLayout::new(&limits, [0; 4], u64::MAX).unwrap();
    assert_eq!(layout.stride, 256);
    let limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 512,
        ..limits
    };
    assert_eq!(
        LodLayout::new(&limits, [0; 4], u64::MAX).unwrap().stride,
        512
    );
}

#[test]
fn frame_params_store_real_history_slot_and_enter_threshold_without_raising_t() {
    let (sources, errors, bins) = fixture();
    let plan = plan(&sources, &errors, &bins).unwrap();
    let request = crate::canvas::RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "history-view".into(),
        rect: crate::canvas::PhysicalCanvasRect::new(0, 0, 65, 65),
        profile: crate::canvas::RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        view_camera: None,
    };
    let registry = super::super::LodViewHistory::default();
    let view = registry.plan(&[request], false, u32::MAX).unwrap();
    let params = LodViewParams::new(&plan, 15, [[0.0; 4]; 4], [65, 65], 2.5)
        .unwrap()
        .with_history(view.for_view(0));
    assert_eq!(params.counts[2], 15);
    assert_eq!(params.history, [0, 1, 0, 1]);
    assert_eq!(params.viewport[2..], [2.5, 2.0]);
    assert_eq!(bytemuck::bytes_of(&params).len(), 224);
}

#[test]
fn retained_level_never_exceeds_current_safe_layer_even_after_threshold_shrink() {
    // 枚举离散关系的数学合同，未模仿GPU浮点区间，也不冒称GPU执行证据。
    for safe in 0..8_u32 {
        for enter in 0..=safe {
            for previous in 0..12 {
                let chosen = if previous <= safe {
                    previous.max(enter)
                } else {
                    enter
                };
                assert!(chosen <= safe);
                assert!(chosen >= enter);
                if previous > safe {
                    assert_eq!(chosen, enter);
                }
            }
        }
    }
}

#[test]
fn select_and_count_real_wgsl_validate_new_binding_and224_byte_uniform() {
    let select = super::super::shader_source::select();
    let count = super::super::shader_source::count();
    for source in [select.as_str(), count.as_str()] {
        let module = naga::front::wgsl::parse_str(source).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        let params = module
            .types
            .iter()
            .find_map(|(_, ty)| {
                matches!(ty.name.as_deref(), Some("LodParams" | "Params")).then_some(&ty.inner)
            })
            .unwrap();
        let naga::TypeInner::Struct { span, .. } = params else {
            panic!("实际Params不是struct");
        };
        assert_eq!(*span, 224);
    }
    let module = naga::front::wgsl::parse_str(&select).unwrap();
    let bindings: Vec<_> = module
        .global_variables
        .iter()
        .filter_map(|(_, global)| global.binding.as_ref())
        .map(|binding| binding.binding)
        .collect();
    assert_eq!(bindings, (0..8).collect::<Vec<_>>());
}

#[test]
fn complete_mask_uses_source_count_lane_without_expanding224_byte_params() {
    let (sources, errors, bins) = fixture();
    let plan = plan(&sources, &errors, &bins).unwrap();
    assert_eq!(std::mem::offset_of!(LodViewParams, source_counts), 176);
    for mask in [0, 1, 1 << 16, 1 << 31, u32::MAX] {
        let params = LodViewParams::new(&plan, 0, [[0.0; 4]; 4], [65, 65], 2.5)
            .unwrap()
            .with_cull_mask(mask)
            .with_interactions(false);
        assert_eq!(params.source_counts[2], mask);
        assert_eq!(bytemuck::bytes_of(&params).len(), 224);
        assert_eq!(
            u32::from_le_bytes(bytemuck::bytes_of(&params)[184..188].try_into().unwrap()),
            mask
        );
        assert_eq!(params.source_counts[3], 1);
        assert_eq!(
            u32::from_le_bytes(bytemuck::bytes_of(&params)[188..192].try_into().unwrap()),
            1
        );
        assert_eq!(params.with_interactions(true).source_counts[3], 0);
    }
}
