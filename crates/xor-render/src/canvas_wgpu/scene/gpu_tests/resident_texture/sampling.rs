//! 独立0传输FS读取实际asset，guard必须独自保留收费到命令和日志最后Drop。
use super::{support::*, *};

pub(super) fn zero_transfer_last_owner(
    mut renderer: WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    submit: bool,
) {
    settle(&mut renderer, device);
    let texture = owner(&renderer, "paint");
    let bytes = texture.1.bytes();
    let budget = renderer.scene.resident_texture_budget.clone();
    let mut pool = FrameUploadPool::new(device, 65536, 8);
    let mut uploads = pool.begin(device).unwrap();
    uploads.retain_frame_resource(texture.1.clone());
    uploads.retain_frame_resource(texture.1.clone());
    assert_eq!(uploads.test_retained_resource_count(), 1);
    let view = texture.0.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let target = probe::draw(device, &mut encoder, &view, [3, 2], true);
    assert_eq!(
        (
            uploads.bytes,
            uploads.copy_commands,
            uploads.scatter_dispatches
        ),
        (0, 0, 0)
    );
    uploads.finish(&mut encoder);
    drop((uploads, view, texture));
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        bytes,
        "独立读取guard拥有实际纹理，bank当前owner已释放"
    );
    if submit {
        queue.submit([encoder.finish()]);
        let actual = frame::read(&target, 8, device, queue);
        super::super::image::save(
            &format!("resident-pure-sampling-submit{submit}"),
            "rgba16f",
            &actual,
        );
        // 调用fixture为常量sRGB(128,128,255)；独立线性参考必须区别非零clear哨兵。
        let middle = ((128.0_f64 / 255.0 + 0.055) / 1.055).powf(2.4);
        for pixel in actual.as_chunks::<8>().0 {
            for (axis, expected) in [middle, middle, 1.0, 1.0].into_iter().enumerate() {
                let offset = axis * 2;
                let value = super::super::hdr_probe::half(u16::from_le_bytes([
                    pixel[offset],
                    pixel[offset + 1],
                ]));
                assert!(
                    value.is_finite() && (value - expected).abs() < 0.001,
                    "纯FS实际sample轴{axis}: {value}/{expected}"
                );
            }
        }
    } else {
        drop(encoder);
    }
    assert_eq!(
        budget.used_bytes(),
        bytes,
        "完成/取消标记不能越过尚未Drop的日志reader"
    );
    drop(pool.begin(device).unwrap());
    assert_eq!(budget.used_bytes(), 0);
}
