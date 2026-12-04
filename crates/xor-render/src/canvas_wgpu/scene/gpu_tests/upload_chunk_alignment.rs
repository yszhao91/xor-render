//! 奇数设备上限下的实际跨块 Copy；取消首帧后由后帧重放逐字节验证。

use super::{device_with_limits, image, visibility};
use crate::canvas_wgpu::uploads::FrameUploadPool;

const DATA_BYTES: usize = 50_000;

fn target(device: &wgpu::Device, size: u64, label: &str) -> wgpu::Buffer {
    assert!(size <= device.limits().max_buffer_size && size.is_multiple_of(4));
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn assert_gpu_bytes(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: &wgpu::Buffer,
    expected: &[u8],
    label: &str,
) {
    // 既有独立回读器创建与目标等长的MAP_READ buffer，仍受65541B上限约束。
    let words = visibility::read_buffer(device, queue, source, 0, source.size());
    let actual = bytemuck::cast_slice::<u32, u8>(&words);
    image::save(label, "bin", actual);
    image::save(&format!("{label}-expected"), "bin", expected);
    assert!(
        actual == expected,
        "{label} 跨块/重放结果不同：actual={} expected={} 首差异={:?}",
        actual.len(),
        expected.len(),
        actual.iter().zip(expected).position(|(a, b)| a != b)
    );
}

#[test]
#[ignore = "真实GPU：maxBufferSize65541按4B取整，第二写跨65540源块并取消重放三个目标"]
fn odd_device_buffer_limit_keeps_cross_chunk_copy_and_replay_aligned() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_buffer_size: 65_541,
            ..Default::default()
        }),
    );
    assert_eq!(device.limits().max_buffer_size, 65_541);
    let first_target = target(&device, DATA_BYTES as u64, "奇数上限第一50000B目标");
    let second_target = target(&device, DATA_BYTES as u64, "奇数上限第二50000B目标");
    let tail_target = target(&device, 16, "跨块之后16B尾部目标");
    // CPU原始载荷独立于上传分段、日志及回读算法，不使用全零或固定重复字节。
    let first: Vec<u8> = (0..DATA_BYTES)
        .map(|index| ((index * 73) ^ (index >> 3) ^ ((index >> 11) * 19)) as u8)
        .collect();
    let second: Vec<u8> = (0..DATA_BYTES)
        .map(|index| ((index * 137 + 29) ^ (index >> 5) ^ ((index >> 9) * 47)) as u8)
        .collect();
    let tail = [
        0x91, 0x4e, 0x72, 0xab, 0xf0, 0x03, 0x8d, 0x56, 0x29, 0xc7, 0x40, 0xee, 0x17, 0x5b, 0xa2,
        0x68,
    ];
    let mut pool = FrameUploadPool::new(&device, 262_144, 8);
    let mut first_encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(&device).unwrap();
    assert_eq!(uploads.max_chunk_bytes(), 65_540);
    // 两个大目标100000B + 尾部16B + 对齐余量16B；实际align8只增加8B空隙。
    uploads.prepare(&device, 100_032).unwrap();
    uploads.write(&mut first_encoder, &first_target, 0, &first);
    assert_eq!((uploads.bytes, uploads.copy_commands), (50_000, 1));
    uploads.write(&mut first_encoder, &second_target, 0, &second);
    assert_eq!(
        (uploads.bytes, uploads.copy_commands),
        (100_000, 3),
        "第二write必须实际分成15540B和34460B两个合法Copy"
    );
    // 首源块已满且容量不是8B倍数，align8超过容量；两次末尾write必须跳过它。
    uploads.write(&mut first_encoder, &tail_target, 0, &tail[..4]);
    uploads.write(&mut first_encoder, &tail_target, 4, &tail[4..]);
    assert_eq!((uploads.bytes, uploads.copy_commands), (100_016, 5));
    uploads.finish(&mut first_encoder);
    drop(uploads);

    let mut replay_encoder = device.create_command_encoder(&Default::default());
    let mut replay = pool.begin(&device).unwrap();
    replay.replay_pending(&mut replay_encoder);
    assert_eq!(
        (replay.bytes, replay.copy_commands),
        (0, 0),
        "后帧不得重传CPU字节"
    );
    assert_eq!(
        (replay.replayed_bytes, replay.replayed_commands),
        (100_016, 5)
    );
    replay.finish(&mut replay_encoder);
    drop(replay);
    drop(first_encoder); // 从未提交首帧，后帧独自消费实际旧暂存来源与目标句柄。
    queue.submit([replay_encoder.finish()]);

    assert_gpu_bytes(
        &device,
        &queue,
        &first_target,
        &first,
        "upload-odd65541-first50000",
    );
    assert_gpu_bytes(
        &device,
        &queue,
        &second_target,
        &second,
        "upload-odd65541-second50000",
    );
    assert_gpu_bytes(
        &device,
        &queue,
        &tail_target,
        &tail,
        "upload-odd65541-tail4plus12",
    );
    let completed = pool.begin(&device).unwrap();
    assert!(
        !completed.scene_rebuild_required,
        "实际后帧完成应清理取消的旧日志"
    );
    drop(completed);
    assert_eq!(pool.test_pending_transfer_count(), 0);
}
