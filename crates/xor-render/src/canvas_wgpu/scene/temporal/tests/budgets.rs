use super::super::budget::{TemporalLayout, TemporalLeases, validate_capture_limits};
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[test]
fn temporal_all_alive_candidate_input_and_held_reader_cannot_refund_early() {
    let layout = TemporalLayout::new(&wgpu::Limits::default(), 1, true).unwrap();
    let (scene, _) = ResourceBudget::with_initial(layout.source_bytes * 3, 0);
    let (target, _) = ResourceBudget::with_initial(layout.view_bytes * 3 + 48, 0);
    let first =
        TemporalLeases::admit(layout, &scene, &target, &mut Default::default(), true).unwrap();
    let submitted = first.candidate.clone();
    drop(first);
    assert_eq!(scene.used_bytes(), layout.source_bytes);
    let second =
        TemporalLeases::admit(layout, &scene, &target, &mut Default::default(), true).unwrap();
    let held_input = second.input.clone();
    assert!(TemporalLeases::admit(layout, &scene, &target, &mut Default::default(), true).is_err());
    drop(second);
    assert_eq!(scene.used_bytes(), layout.source_bytes * 2);
    assert!(TemporalLeases::admit(layout, &scene, &target, &mut Default::default(), true).is_err());
    drop(submitted);
    let third =
        TemporalLeases::admit(layout, &scene, &target, &mut Default::default(), true).unwrap();
    drop((third, held_input));
    assert_eq!(scene.used_bytes(), 0);
    assert_eq!(target.used_bytes(), 0);
}

#[test]
fn temporal_exact_joint_domains_accept_and_one_byte_rejects_atomically() {
    let layout = TemporalLayout::new(&wgpu::Limits::default(), 3, true).unwrap();
    for (scene_bytes, target_bytes, accepted) in [
        (layout.source_bytes * 2, layout.view_bytes + 16, true),
        (layout.source_bytes * 2 - 1, layout.view_bytes + 16, false),
        (layout.source_bytes * 2, layout.view_bytes + 15, false),
    ] {
        let (scene, _) = ResourceBudget::with_initial(scene_bytes, 0);
        let (target, _) = ResourceBudget::with_initial(target_bytes, 0);
        let result = TemporalLeases::admit(layout, &scene, &target, &mut Default::default(), true);
        assert_eq!(result.is_ok(), accepted);
        drop(result);
        assert_eq!(scene.used_bytes(), 0);
        assert_eq!(target.used_bytes(), 0);
    }
    let (scene, _) = ResourceBudget::with_initial(layout.source_bytes * 2, 0);
    let (target, _) = ResourceBudget::with_initial(layout.view_bytes, 0);
    let attrs =
        TemporalLeases::admit(layout, &scene, &target, &mut Default::default(), false).unwrap();
    assert!(attrs.capture.is_none());
}

#[test]
fn temporal_actual_stride_whole_binding_and_dispatch_are_prevalidated() {
    let mut limits = wgpu::Limits::default();
    let plan = TemporalLayout::new(&limits, 65, true).unwrap();
    assert_eq!(plan.source_bytes, 65 * 144);
    assert_eq!(plan.dispatch, [2, 1]);
    assert_eq!(plan.view_stride, 256);
    assert_eq!(plan.view_bytes, 4096);
    limits.max_storage_buffer_binding_size = plan.source_bytes - 1;
    assert!(TemporalLayout::new(&limits, 65, true).is_err());
    limits = wgpu::Limits::default();
    limits.min_uniform_buffer_offset_alignment = 3;
    assert!(TemporalLayout::new(&limits, 1, true).is_err());
    limits = wgpu::Limits::default();
    limits.max_compute_workgroups_per_dimension = 1;
    assert!(TemporalLayout::new(&limits, 65, true).is_err());
    // Direct Storage无ID的VS六槽由Surface验证；Capture独立五槽，不要求虚假八槽。
    limits = wgpu::Limits::default();
    limits.max_storage_buffers_per_shader_stage = 6;
    validate_capture_limits(&limits, true, true).unwrap();
    assert_eq!(
        TemporalLayout::new(&limits, 65, true).unwrap().dispatch,
        [2, 1]
    );
    limits.max_storage_buffers_per_shader_stage = 4;
    assert!(validate_capture_limits(&limits, true, true).is_err());
    // 合法Attributes复制+Vertex两槽不依赖Compute；不构造或伪称真实GPU Device。
    limits.max_storage_buffers_per_shader_stage = 2;
    limits.max_compute_invocations_per_workgroup = 0;
    limits.max_compute_workgroup_size_x = 0;
    limits.max_compute_workgroups_per_dimension = 0;
    validate_capture_limits(&limits, false, true).unwrap();
    assert_eq!(
        TemporalLayout::new(&limits, 65, false).unwrap().dispatch,
        [0, 0]
    );
    assert!(validate_capture_limits(&limits, false, false).is_err());
}
