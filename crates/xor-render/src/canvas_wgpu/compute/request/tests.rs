use super::*;
use crate::canvas_wgpu::compute::{
    ComputeBinding, ComputeBindingResource, ComputeBufferInput, ComputeReadRange,
};

const WGSL: &str = r#"
struct Settings { n:u32, padding:vec3<u32> }
@group(0) @binding(0) var<uniform> settings:Settings;
@group(0) @binding(1) var<storage,read> source:array<u32>;
@group(0) @binding(2) var<storage,read_write> destination:array<u32>;
@compute @workgroup_size(8) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
 if id.x<settings.n {destination[id.x]=source[id.x];}
}"#;
fn metadata() -> (Vec<BindingLayout>, [u32; 3]) {
    let module =
        xor_xsl::shader_module::compile_shader_module(WGSL, "host-shape.wgsl", &Default::default())
            .unwrap();
    super::super::layout::reflect(module.reflection(), &wgpu::Limits::default()).unwrap()
}
fn recipe() -> ComputeDispatchRequest {
    ComputeDispatchRequest {
        buffers: vec![
            ComputeBufferInput {
                slot: 0,
                kind: ComputeBufferKind::Uniform,
                size: 32,
                initial: Vec::new(),
            },
            ComputeBufferInput {
                slot: 1,
                kind: ComputeBufferKind::Storage,
                size: 76,
                initial: Vec::new(),
            },
            ComputeBufferInput {
                slot: 2,
                kind: ComputeBufferKind::Storage,
                size: 76,
                initial: Vec::new(),
            },
        ],
        bindings: vec![
            ComputeBinding {
                group: 0,
                binding: 0,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: 0,
                    offset: 0,
                    size: 32,
                },
            },
            ComputeBinding {
                group: 0,
                binding: 1,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: 1,
                    offset: 0,
                    size: 76,
                },
            },
            ComputeBinding {
                group: 0,
                binding: 2,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: 2,
                    offset: 0,
                    size: 76,
                },
            },
        ],
        workgroups: [3, 1, 1],
        readback: vec![ComputeReadRange {
            buffer_slot: 2,
            offset: 0,
            size: 76,
        }],
        ..Default::default()
    }
}
#[test]
fn real_core_layout_projects_buffer_sizes_and_tight_readback_without_gpu() {
    let (bindings, wg) = metadata();
    let shape = shape(
        &bindings,
        wg,
        &recipe(),
        &wgpu::Limits::default(),
        Default::default(),
    )
    .unwrap();
    assert_eq!(shape.buffer_bytes, 184);
    assert_eq!(shape.readback_gpu_bytes, 76);
    assert_eq!(shape.readback_cpu_bytes, 76);
    assert!(!shape.no_work);
    assert_eq!(bindings[0].buffer().unwrap().1, 32);
    assert_eq!(bindings[1].buffer().unwrap().2, Some(4));
}
#[test]
fn no_work_keeps_logical_zero_without_fake_array_element() {
    let (bindings, wg) = metadata();
    let mut r = recipe();
    r.workgroups = [0, 1, 1];
    for index in [1, 2] {
        r.buffers[index].size = 0;
        set_size(&mut r.bindings[index], 0);
    }
    r.readback[0].size = 0;
    let shape = shape(
        &bindings,
        wg,
        &r,
        &wgpu::Limits::default(),
        Default::default(),
    )
    .unwrap();
    assert!(shape.no_work);
    assert_eq!(shape.buffers[1].logical, 0);
    assert_eq!(shape.readback_cpu_bytes, 0);
}
#[test]
fn unknown_duplicate_type_and_offset_never_pass_shape_admission() {
    let (bindings, wg) = metadata();
    let rejects = |r| {
        shape(
            &bindings,
            wg,
            &r,
            &wgpu::Limits::default(),
            Default::default(),
        )
        .is_err()
    };
    let mut r = recipe();
    r.bindings[2].binding = 9;
    assert!(rejects(r));
    let mut r = recipe();
    r.bindings[2].binding = 1;
    assert!(rejects(r));
    let mut r = recipe();
    r.buffers[1].kind = ComputeBufferKind::Uniform;
    assert!(rejects(r));
    let mut r = recipe();
    set_offset(&mut r.bindings[1], 4);
    assert!(rejects(r));
    let mut r = recipe();
    r.buffers[1].slot = 0;
    assert!(rejects(r));
}
#[test]
fn range_overflow_dispatch_and_readback_limits_are_checked_before_creation() {
    let (bindings, wg) = metadata();
    let rejects = |r| {
        shape(
            &bindings,
            wg,
            &r,
            &wgpu::Limits::default(),
            Default::default(),
        )
        .is_err()
    };
    let mut r = recipe();
    set_offset(&mut r.bindings[1], u64::MAX);
    assert!(rejects(r));
    let mut r = recipe();
    r.readback[0].offset = u64::MAX;
    assert!(rejects(r));
    let mut r = recipe();
    r.workgroups = [u32::MAX, 1, 1];
    assert!(rejects(r));
    let mut r = recipe();
    r.buffers[2].size = (1 << 20) + 4;
    set_size(&mut r.bindings[2], r.buffers[2].size);
    r.readback[0].size = r.buffers[2].size;
    assert!(rejects(r));
    let mut r = recipe();
    r.buffers[2].size = u64::MAX;
    assert!(rejects(r));
}
#[test]
fn writable_overlap_rejects_while_disjoint_alias_preserves_single_allocation() {
    let (bindings, wg) = metadata();
    let mut r = recipe();
    r.buffers[1].size = 512;
    r.buffers.remove(2);
    set_slot(&mut r.bindings[2], 1);
    r.readback[0].buffer_slot = 1;
    assert!(shape(
        &bindings,
        wg,
        &r,
        &wgpu::Limits::default(),
        Default::default()
    )
    .is_err());
    set_offset(&mut r.bindings[2], 256);
    r.readback[0].offset = 256;
    let shape = shape(
        &bindings,
        wg,
        &r,
        &wgpu::Limits::default(),
        Default::default(),
    )
    .unwrap();
    assert_eq!(shape.buffers.len(), 2);
    assert_eq!(shape.buffer_bytes, 544);
    assert_eq!(shape.bindings[1].buffer_index(), Some(1));
    assert_eq!(shape.bindings[2].buffer_index(), Some(1));
}

fn set_offset(b: &mut ComputeBinding, v: u64) {
    let ComputeBindingResource::Buffer { offset, .. } = &mut b.resource else {
        panic!("真实buffer绑定")
    };
    *offset = v;
}
fn set_size(b: &mut ComputeBinding, v: u64) {
    let ComputeBindingResource::Buffer { size, .. } = &mut b.resource else {
        panic!("真实buffer绑定")
    };
    *size = v;
}
fn set_slot(b: &mut ComputeBinding, v: u32) {
    let ComputeBindingResource::Buffer { buffer_slot, .. } = &mut b.resource else {
        panic!("真实buffer绑定")
    };
    *buffer_slot = v;
}
