//! 同一共同帧中的Compute→Copy；独立wrapping整数公式包含完整前后guard。
use super::{fixture::Program, ownership::Owner};
use crate::canvas_wgpu::resource_budget::ResourceBudget;
use serde_json::{json, Value};
use std::{
    num::NonZeroU64,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use wgpu::util::DeviceExt;
use xor_gpu::GpuContext;
const GUARD: u32 = 0x6a09_e667;

pub(super) fn case(
    language: &str,
    context: &Arc<GpuContext>,
    budget: &ResourceBudget,
    program: &Arc<Program>,
    count: u32,
    gain: u32,
) -> Value {
    assert_eq!(budget.used_bytes(), 0);
    let device = context.device();
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let input: Vec<u32> = (0..count).map(|i| u32::MAX - i * 0x0102_0305).collect();
    let input_binding = if input.is_empty() {
        vec![GUARD]
    } else {
        input.clone()
    };
    let prefix_bytes = u64::from(device.limits().min_storage_buffer_offset_alignment).max(4);
    assert_eq!(prefix_bytes % 4, 0);
    let prefix_words = prefix_bytes as usize / 4;
    let payload_words = count.max(1) as usize;
    let mut expected = vec![GUARD; prefix_words + payload_words + 4];
    for index in 0..count as usize {
        let source = (index / 8) * 8 + 7 - index % 8;
        expected[prefix_words + index] = input
            .get(source)
            .copied()
            .unwrap_or(0)
            .wrapping_mul(gain)
            .wrapping_add(11);
    }
    let initial = vec![GUARD; expected.len()];
    let sizes = [
        16,
        input_binding.len() as u64 * 4,
        initial.len() as u64 * 4,
        initial.len() as u64 * 4,
    ];
    let total = sizes.iter().sum();
    let mut reservation = budget.reserve(total).unwrap();
    let leases = std::array::from_fn(|i| reservation.lease(sizes[i]).unwrap());
    drop(reservation);
    let buffers = [
        initialized(
            device,
            "Module Uniform16",
            &[count, 11, 0, 0],
            wgpu::BufferUsages::UNIFORM,
        ),
        initialized(
            device,
            "Module readonly runtime input",
            &input_binding,
            wgpu::BufferUsages::STORAGE,
        ),
        initialized(
            device,
            "Module guarded output",
            &initial,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        ),
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Module actual MAP_READ"),
            size: sizes[3],
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        }),
    ];
    for (buffer, bytes) in buffers.iter().zip(sizes) {
        assert_eq!(buffer.size(), bytes);
    }
    let owner = Arc::new(Owner {
        buffers,
        _leases: leases,
        _program: Arc::clone(program),
        context: Arc::clone(context),
        submitted: AtomicU64::new(0),
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Module actual three reflected bindings"),
        layout: &program.pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: owner.buffers[0].as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: owner.buffers[1].as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &owner.buffers[2],
                    offset: prefix_bytes,
                    size: NonZeroU64::new(payload_words as u64 * 4),
                }),
            },
        ],
    });
    assert_eq!(budget.used_bytes(), total);
    let mut frame = context.create_frame_encoder(Some("Module language GPU gate shared frame"));
    if count != 0 {
        let mut pass = frame.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&program.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(count.div_ceil(8), 1, 1);
    }
    frame.copy_buffer_to_buffer(&owner.buffers[2], 0, &owner.buffers[3], 0, sizes[3]);
    owner.register(&mut frame);
    assert_eq!(owner.submitted.load(Ordering::Acquire), 0);
    let receipt = context.submit_frame(frame.finish()).unwrap();
    assert_eq!(owner.submitted.load(Ordering::Acquire), receipt.sequence());
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    owner.buffers[3].map_async(wgpu::MapMode::Read, .., move |result| {
        send.send(result).unwrap();
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(receipt.submission_index().clone()),
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    let error = pollster::block_on(validation.pop());
    assert!(error.is_none(), "Module dispatch/copy验证失败：{error:?}");
    receive
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap();
    let bytes = owner.buffers[3].get_mapped_range(..).to_vec();
    owner.buffers[3].unmap();
    let actual: Vec<u32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| u32::from_le_bytes(*v))
        .collect();
    let result = json!({
        "count": count, "gain": gain, "constants": if gain == 3 { json!([]) } else { json!([["7",5.0]]) },
        "dispatch": if count == 0 { None } else { Some([count.div_ceil(8),1,1]) },
        "input_u32": input, "actual_full_u32": actual, "expected_full_u32": expected,
        "guard": GUARD, "prefix_words": prefix_words, "payload_words": payload_words, "suffix_words": 4,
        "binding_offset": prefix_bytes, "binding_size": payload_words * 4,
        "buffer_sizes": sizes, "charged_during": total, "submission_sequence": receipt.sequence(),
        "encoded_dispatches": u32::from(count != 0),
        "actual_raw_sha256": super::report::sha(&bytes),
    });
    drop(group);
    drop(owner);
    assert_eq!(budget.used_bytes(), 0, "GPU完成后最后Owner退款");
    super::report::case(language, count, gain, &result);
    assert_eq!(
        actual, expected,
        "完整u32/guard偏离独立wrapping oracle: {result}"
    );
    result
}

fn initialized(
    device: &wgpu::Device,
    label: &str,
    values: &[u32],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(values),
        usage,
    })
}
