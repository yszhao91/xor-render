//! DFG完整实际half字节回读另submit；其完成/CPU耗时与受测跨度分离。
use super::model::Readback;
use crate::canvas_wgpu::scene::environment::EnvironmentTextureBinding;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use web_time::{Duration, Instant};

pub(super) fn read(
    output: &EnvironmentTextureBinding,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (Option<Vec<u8>>, Readback, Vec<String>) {
    let started = Instant::now();
    let mut failures = Vec::new();
    let width = output.texture.width();
    let height = output.texture.height();
    let stride = (width * 8).div_ceil(256) * 256;
    let rows_per_buffer =
        (device.limits().max_buffer_size / u64::from(stride)).min(u64::from(height));
    assert!(rows_per_buffer > 0, "实际Device需至少一行完整DFG回读");
    let rows_per_buffer = rows_per_buffer as u32;
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut buffers = Vec::new();
    let mut receivers = Vec::new();
    let mut y = 0;
    while y < height {
        let rows = rows_per_buffer.min(height - y);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("DFG sentinel independent actual bytes"),
            size: u64::from(stride) * u64::from(rows),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &output.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(rows),
                },
            },
            wgpu::Extent3d {
                width,
                height: rows,
                depth_or_array_layers: 1,
            },
        );
        let (tx, rx) = mpsc::channel();
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result.is_ok());
        });
        buffers.push(buffer);
        receivers.push(rx);
        y += rows;
    }
    let completion = Arc::new(AtomicBool::new(false));
    let completed = completion.clone();
    // 仪表读取原Texture的配对票据也持至本次实际完成或命令丢弃。
    let lease = output.lease.clone();
    encoder.on_submitted_work_done(move || {
        completed.store(true, Ordering::Release);
        drop(lease);
    });
    let index = queue.submit([encoder.finish()]);
    if device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .is_err()
    {
        failures.push("实际LUT回读poll失败".into());
    }
    let map_results: Vec<_> = receivers
        .into_iter()
        .map(|rx| rx.recv_timeout(Duration::from_secs(5)).unwrap_or(false))
        .collect();
    let callback_completed = completion.load(Ordering::Acquire);
    if !callback_completed || map_results.iter().any(|success| !success) {
        failures.push("实际LUT回读callback或map缺失".into());
    }
    let bytes = map_results.iter().all(|success| *success).then(|| {
        let mut bytes = Vec::with_capacity((width * height * 8) as usize);
        for buffer in &buffers {
            let mapped = buffer.slice(..).get_mapped_range();
            for row in mapped.chunks_exact(stride as usize) {
                bytes.extend_from_slice(&row[..width as usize * 8]);
            }
            drop(mapped);
            buffer.unmap();
        }
        bytes
    });
    let record = Readback {
        submission_index: format!("{index:?}"),
        callback_completed,
        map_results,
        buffer_count: buffers.len(),
        buffer_bytes: buffers.iter().map(wgpu::Buffer::size).sum(),
        cpu_ns: started.elapsed().as_nanos(),
    };
    (bytes, record, failures)
}
