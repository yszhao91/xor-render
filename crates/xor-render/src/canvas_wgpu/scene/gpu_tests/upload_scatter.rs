//! GPU 批量更新必须核对字节、未改槽位、二维尾部和同预算 Copy 降级。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

pub(super) fn check<const WORDS: usize>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    count: usize,
    budget: u64,
    expected_scatter: bool,
) where
    [u32; WORDS]: bytemuck::Pod,
{
    let mut pool = FrameUploadPool::new(device, budget, 8).with_scatter(device, true);
    let target = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sparse update exact words"),
        size: (8 + (count * 7 + 1) * WORDS) as u64 * 4,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let writes = (0..count)
        .map(|i| {
            (
                i * 7,
                core::array::from_fn(|word| {
                    (i as u32).wrapping_mul(0x13579) ^ (word as u32).wrapping_add(0x7fc00001)
                }),
            )
        })
        .collect::<Vec<(usize, [u32; WORDS])>>();
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(device).unwrap();
    let capacity = (count as u64 * (WORDS as u64 * 4 + 8) + 65536).next_power_of_two();
    uploads.prepare(device, capacity).unwrap();
    uploads.prepare_scatter(device, capacity);
    let scattered = uploads.write_scattered(&mut encoder, &target, 32, &writes);
    assert_eq!(scattered, expected_scatter);
    if !scattered {
        for (slot, value) in &writes {
            uploads.write(
                &mut encoder,
                &target,
                32 + *slot as u64 * WORDS as u64 * 4,
                bytemuck::bytes_of(value),
            );
        }
    }
    assert_eq!(uploads.scatter_dispatches, u32::from(scattered));
    assert!(uploads.reserved() <= budget);
    uploads.finish(&mut encoder);
    drop(uploads);
    queue.submit([encoder.finish()]);
    let actual = super::visibility::read_buffer(device, queue, &target, 0, target.size());
    let mut expected = vec![0_u32; target.size() as usize / 4];
    for (slot, value) in writes {
        expected[8 + slot * WORDS..8 + (slot + 1) * WORDS].copy_from_slice(&value);
    }
    assert_eq!(
        actual, expected,
        "必须保留未更新槽位、原始 NaN 位和节点头部"
    );
    eprintln!("真实 GPU sparse upload：records={count} width={WORDS} scatter={scattered}");
}

#[test]
#[ignore = "真实 GPU：零/阈值/二维分派尾部和原始字位、48 B节点地址保持精确"]
fn batched_scatter_updates_exact_words_at_boundaries_and_preserves_untouched_slots() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_compute_workgroups_per_dimension: 256,
            ..Default::default()
        }),
    );
    for count in [0, 255, 256, 257, 4097, 65537] {
        check::<3>(&device, &queue, count, 128 * 1024 * 1024, count >= 256);
    }
    check::<12>(&device, &queue, 65537, 128 * 1024 * 1024, true);
}

#[test]
#[ignore = "真实 GPU：GPU补丁无额外预算时仍通过原小Copy完成，不引入新拒绝"]
fn scarce_upload_budget_keeps_copy_fallback_without_losing_updates() {
    let (device, queue) = device(false);
    check::<3>(&device, &queue, 4097, 256 * 1024, false);
}
