//! 真实Buffer/Texture位码读取；RHI单测不冒称已执行完整生产质量门禁。
use super::super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::environment::{EnvironmentBufferBinding, EnvironmentTextureBinding},
    uploads::{EnvironmentSourceRows, FrameUploadPool},
};
mod readback;

fn resources(
    device: &wgpu::Device,
    extent: [u32; 2],
) -> (
    ResourceBudget,
    EnvironmentTextureBinding,
    EnvironmentBufferBinding,
) {
    let bytes = u64::from(extent[0]) * u64::from(extent[1]) * 8;
    let budget = ResourceBudget::with_initial(bytes + 64, 0).0;
    let mut reservation = budget.reserve(bytes + 64).unwrap();
    let source_lease = reservation.lease(bytes).unwrap();
    let params_lease = reservation.lease(64).unwrap();
    drop(reservation);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("E39实际SourceRow目的地"),
        size: wgpu::Extent3d {
            width: extent[0],
            height: extent[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let params = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E39实际参数目的地"),
        size: 64,
        usage: wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    (
        budget,
        EnvironmentTextureBinding {
            texture,
            view,
            lease: source_lease,
        },
        EnvironmentBufferBinding {
            buffer: params,
            lease: params_lease,
        },
    )
}

fn read_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    binding: &EnvironmentBufferBinding,
) -> Vec<u8> {
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E39参数位码回读"),
        size: 64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&binding.buffer, 0, &readback, 0, 64);
    let (sender, receiver) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
        sender.send(result).unwrap();
    });
    queue.submit([encoder.finish()]);
    support::frame::wait(device);
    receiver
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    let bytes = readback.slice(..).get_mapped_range().to_vec();
    readback.unmap();
    bytes
}

#[test]
#[ignore = "真实GPU：source多chunk/nonzeroOrigin和params原取消，NoRender actual replay完成位码proof"]
fn original_source_and_params_cancelled_but_actual_replay_completes_every_fragment() {
    let limits = wgpu::Limits {
        max_buffer_size: 65541,
        ..Default::default()
    };
    let (device, queue) = device_with_limits(false, Some(limits));
    let (budget, source, params) = resources(&device, [1024, 512]);
    let mut pool = FrameUploadPool::new(&device, 512 * 1024, 8);
    let pixel: [u16; 4] = [0x3c00, 0x4000, 0x4200, 0x3c00];
    let data: Vec<u8> = (0..1024 * 17)
        .flat_map(|_| pixel.iter().flat_map(|value| value.to_le_bytes()))
        .collect();
    let parameter_data = std::array::from_fn(|index| index as u8);
    let mut original = device.create_command_encoder(&Default::default());
    let mut frame = pool.begin(&device).unwrap();
    let rows = EnvironmentSourceRows {
        full_extent: [1024, 512],
        origin_y: 7,
        row_count: 17,
        data: &data,
    };
    rows.validate(frame.max_chunk_bytes()).unwrap();
    frame
        .prepare(&device, rows.padded_bytes().unwrap() + 3 * 8192 + 512 + 72)
        .unwrap();
    frame.retain_resource(source.lease.clone());
    frame.retain_resource(params.lease.clone());
    let source_receipt = frame.write_environment_source_rows(&mut original, &source.texture, rows);
    let params_receipt =
        frame.write_environment_params(&mut original, &params.buffer, &parameter_data);
    assert!(
        frame.copy_commands >= 4,
        "Source必须实际分到至少3块，参数另有真实Copy"
    );
    frame.finish(&mut original);
    drop(frame);
    let mut held = device.create_command_encoder(&Default::default());
    let mut no_render = pool.begin(&device).unwrap();
    let snapshot = no_render.environment_replay_snapshot();
    assert_eq!(
        (snapshot.source_bytes, snapshot.parameters_bytes),
        (17 * 8192, 64)
    );
    assert!(snapshot.has_source_journal);
    no_render.replay_pending(&mut held);
    no_render.finish(&mut held);
    drop(no_render);
    drop(original);
    assert!(!source_receipt.is_completed());
    assert!(
        !source_receipt.is_cancelled_or_idle(),
        "真实NoRender持日志时不能误判全取消"
    );
    let mut actual = device.create_command_encoder(&Default::default());
    let mut no_render = pool.begin(&device).unwrap();
    assert_eq!(no_render.environment_replay_snapshot(), snapshot);
    no_render.replay_pending(&mut actual);
    assert_eq!(no_render.replayed_bytes, snapshot.source_bytes + 64);
    no_render.finish(&mut actual);
    drop(no_render);
    queue.submit([actual.finish()]);
    support::frame::wait(&device);
    assert!(source_receipt.is_completed() && params_receipt.is_completed());
    let source_bytes = readback::source_rows(&source, &device, &queue);
    super::super::super::super::image::save(
        "e39-replay-source-real-bytes",
        "rgba16f",
        &source_bytes,
    );
    for y in 0..512 {
        for x in 0..1024 {
            let expected = if (7..24).contains(&y) { pixel } else { [0; 4] };
            let start = (y * 1024 + x) * 8;
            let actual: [u16; 4] = std::array::from_fn(|component| {
                let offset = start + component * 2;
                u16::from_le_bytes(source_bytes[offset..offset + 2].try_into().unwrap())
            });
            assert_eq!(actual, expected, "实际全源位码像素({x},{y})");
        }
    }
    let actual_params = read_buffer(&device, &queue, &params);
    assert_eq!(actual_params.as_slice(), &parameter_data);
    super::super::super::super::image::save("e39-replay-params-real-bytes", "bin", &actual_params);
    drop(held);
    let empty = pool.begin(&device).unwrap();
    assert!(!empty.environment_replay_snapshot().has_source_journal);
    drop(empty);
    drop(source);
    drop(params);
    assert_eq!(
        budget.used_bytes(),
        0,
        "receipt只元数据，不得隐藏GPU/Lease owner"
    );
    assert!(source_receipt.is_completed() && params_receipt.is_completed());
}

#[test]
#[ignore = "真实GPU：所有source命令取消仍保原全域重建，receipt可重试同range并实际完成"]
fn all_cancelled_source_receipt_retires_and_same_range_can_retry() {
    let (device, queue) = device(false);
    let (_, source, params) = resources(&device, [37, 19]);
    let mut pool = FrameUploadPool::new(&device, 2 * 65536, 8);
    let bytes = vec![0; 37 * 3 * 8];
    let rows = EnvironmentSourceRows {
        full_extent: [37, 19],
        origin_y: 7,
        row_count: 3,
        data: &bytes,
    };
    let mut original = device.create_command_encoder(&Default::default());
    let mut frame = pool.begin(&device).unwrap();
    frame.prepare(&device, 4096).unwrap();
    frame.retain_resource(source.lease.clone());
    frame.retain_resource(params.lease.clone());
    let receipt = frame.write_environment_source_rows(&mut original, &source.texture, rows);
    let params_receipt = frame.write_environment_params(&mut original, &params.buffer, &[7; 64]);
    frame.finish(&mut original);
    drop(frame);
    drop(original);
    let mut retry = pool.begin(&device).unwrap();
    assert!(retry.scene_rebuild_required);
    assert!(!retry.environment_replay_snapshot().has_source_journal);
    assert!(receipt.is_cancelled_or_idle() && params_receipt.is_cancelled_or_idle());
    assert!(!receipt.is_completed() && !params_receipt.is_completed());
    retry.prepare(&device, 4096).unwrap();
    retry.retain_resource(source.lease.clone());
    retry.retain_resource(params.lease.clone());
    let mut command = device.create_command_encoder(&Default::default());
    let new = retry.write_environment_source_rows(&mut command, &source.texture, rows);
    let new_params = retry.write_environment_params(&mut command, &params.buffer, &[7; 64]);
    retry.finish(&mut command);
    drop(retry);
    queue.submit([command.finish()]);
    support::frame::wait(&device);
    assert!(new.is_completed() && new_params.is_completed());
    assert!(
        !receipt.is_completed() && !params_receipt.is_completed(),
        "新range重试不能伪改旧attempt的历史事实"
    );
    assert_eq!(read_buffer(&device, &queue, &params), vec![7; 64]);
}
