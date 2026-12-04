//! 独立整数oracle与作者ABI数据；不调用Shader反射的算法来计算期望。
use super::super::*;
const GUARD: u32 = 0x6a09_e667;
pub(super) fn request(count: u32, seed: u32) -> ComputeDispatchRequest {
    let bytes = u64::from(count) * 4;
    ComputeDispatchRequest {
        buffers: vec![
            ComputeBufferInput {
                slot: 0,
                kind: ComputeBufferKind::Uniform,
                size: 16,
                initial: words(&[count, 11, 0, 0]),
            },
            ComputeBufferInput {
                slot: 1,
                kind: ComputeBufferKind::Storage,
                size: bytes,
                initial: words(&input(count, seed)),
            },
            ComputeBufferInput {
                slot: 2,
                kind: ComputeBufferKind::Storage,
                size: bytes,
                initial: vec![],
            },
        ],
        bindings: vec![
            ComputeBinding {
                group: 0,
                binding: 0,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: 0,
                    offset: 0,
                    size: 16,
                },
            },
            ComputeBinding {
                group: 0,
                binding: 1,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: 1,
                    offset: 0,
                    size: bytes,
                },
            },
            ComputeBinding {
                group: 0,
                binding: 2,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: 2,
                    offset: 0,
                    size: bytes,
                },
            },
        ],
        workgroups: [count.div_ceil(8), 1, 1],
        readback: vec![ComputeReadRange {
            buffer_slot: 2,
            offset: 0,
            size: bytes,
        }],
        ..Default::default()
    }
}
pub(super) fn guarded(count: u32, seed: u32, alignment: u32) -> (ComputeDispatchRequest, usize) {
    let mut request = request(count, seed);
    if count == 0 {
        return (request, 0);
    }
    let offset = u64::from(alignment).max(4);
    let prefix = offset as usize / 4;
    let words_count = prefix + count as usize + 4;
    request.buffers[2].size = words_count as u64 * 4;
    request.buffers[2].initial = words(&vec![GUARD; words_count]);
    if let ComputeBindingResource::Buffer { offset: actual, .. } = &mut request.bindings[2].resource
    {
        *actual = offset;
    }
    request.readback[0].size = request.buffers[2].size;
    (request, prefix)
}
pub(super) fn expected(count: u32, gain: u32, seed: u32) -> Vec<u32> {
    let input = input(count, seed);
    (0..count as usize)
        .map(|i| {
            input
                .get(i / 8 * 8 + 7 - i % 8)
                .copied()
                .unwrap_or(0)
                .wrapping_mul(gain)
                .wrapping_add(11)
        })
        .collect()
}
pub(super) fn expected_guarded(count: u32, gain: u32, seed: u32, prefix: usize) -> Vec<u32> {
    let mut result = vec![GUARD; prefix];
    result.extend(expected(count, gain, seed));
    result.extend([GUARD; 4]);
    result
}
pub(super) fn decode(bytes: &[u8]) -> Vec<u32> {
    let (chunks, tail) = bytes.as_chunks::<4>();
    assert!(tail.is_empty());
    chunks.iter().map(|v| u32::from_le_bytes(*v)).collect()
}
fn input(count: u32, seed: u32) -> Vec<u32> {
    (0..count)
        .map(|i| seed.wrapping_sub(i.wrapping_mul(0x0102_0305)))
        .collect()
}
fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
