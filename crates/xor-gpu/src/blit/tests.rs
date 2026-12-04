//! 原生真实GPU像素合同；不以CPU复制或着色公式镜像替代原共享blit出图。
use super::GpuTextureBlit;
use crate::{GpuContext, GpuErrorScope};
use std::{
    future::Future,
    sync::{Arc, mpsc},
    task::{Context, Poll, Wake, Waker},
    time::Duration,
};

const WIDTH: u32 = 3;
const HEIGHT: u32 = 2;
const ROW_BYTES: u32 = 256;
// 行/列/通道均不对称；透明像素仍有RGB，可揭示误混合/预乘以及翻转/通道交换。
const INPUT: [[u8; 4]; 6] = [
    [11, 67, 193, 0],
    [131, 29, 5, 77],
    [250, 118, 42, 255],
    [47, 203, 89, 31],
    [5, 149, 221, 182],
    [179, 12, 95, 213],
];

#[test]
#[ignore = "需要实际GPU；统一验收时显式执行"]
fn odd_width_rgba_blit_preserves_pixels_in_linear_and_srgb_formats() {
    let context = gpu_context();
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb,
    ] {
        verify_format(&context, format);
    }
}

fn verify_format(context: &GpuContext, format: wgpu::TextureFormat) {
    let device = context.device();
    let scope = GpuErrorScope::begin(device);
    let extent = wgpu::Extent3d {
        width: WIDTH,
        height: HEIGHT,
        depth_or_array_layers: 1,
    };
    let texture = |usage, label| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let source = texture(
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        "blit独立RGBA原件",
    );
    let target = texture(
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        "blit实际颜色附件",
    );
    context.queue().write_texture(
        source.as_image_copy(),
        INPUT.as_flattened(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(WIDTH * 4),
            rows_per_image: Some(HEIGHT),
        },
        extent,
    );
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("blit真实像素读回"),
        size: u64::from(ROW_BYTES * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let blit = GpuTextureBlit::new(device, format);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("blit像素合同"),
    });
    blit.encode(
        &mut encoder,
        &source.create_view(&Default::default()),
        &target.create_view(&Default::default()),
    );
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ROW_BYTES),
                rows_per_image: Some(HEIGHT),
            },
        },
        extent,
    );
    context.queue().submit([encoder.finish()]);
    let (sender, receiver) = mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            sender.send(result).unwrap();
        });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .expect("GPU完成blit与映射");
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("原GPU映射回调")
        .expect("映射成功");
    block_on(scope.finish()).expect("blit创建与执行无Validation/Internal/OOM错误");
    context.ensure_available().expect("设备保持可用");
    let mapped = readback.slice(..).get_mapped_range();
    let mut max_error = 0;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let expected = INPUT[(y * WIDTH + x) as usize];
            let first = (y * ROW_BYTES + x * 4) as usize;
            for channel in 0..4 {
                let actual = mapped[first + channel];
                let error = actual.abs_diff(expected[channel]);
                max_error = max_error.max(error);
                assert!(
                    error <= 1,
                    "{format:?} 像素({x},{y})通道{channel}: actual={actual}, expected={}；检查上下翻转、alpha或重复gamma",
                    expected[channel]
                );
            }
        }
    }
    drop(mapped);
    readback.unmap();
    eprintln!("blit实际像素 {format:?} {WIDTH}x{HEIGHT}: 最大通道量化误差={max_error}");
}

// 沿现有真实GPU测试的Factory和Wake习惯；仅测试宿主等待，不增加生产调度器。
fn gpu_context() -> Arc<GpuContext> {
    let backends = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let context = block_on(GpuContext::request(
        instance,
        &wgpu::RequestAdapterOptions::default(),
        |_| wgpu::DeviceDescriptor::default(),
    ))
    .expect("像素合同需要真实GPU，不能缺设备后声称通过");
    eprintln!("blit实际设备：{:?}", context.adapter().get_info());
    context
}

struct ThreadWake(std::thread::Thread);
impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}
fn block_on<T>(future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(ThreadWake(std::thread::current())));
    let mut task = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut task) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}
