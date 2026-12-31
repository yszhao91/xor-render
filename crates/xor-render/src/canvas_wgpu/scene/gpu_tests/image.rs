//! 真正回读颜色附件，对比 Delta 与完整装配的绘制结果。

use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

/// 专项证据只追加，实际测试未设置目录时不写磁盘。
pub(in crate::canvas_wgpu::scene) fn save(name: &str, extension: &str, bytes: &[u8]) {
    if let Some(directory) = std::env::var_os("XOR_RENDER_EVIDENCE_DIR") {
        use std::io::Write;
        let backend = std::env::var("XOR_RENDER_TEST_BACKEND").unwrap();
        let path = std::path::Path::new(&directory).join(format!("{backend}-{name}.{extension}"));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap()
            .write_all(bytes)
            .unwrap();
    }
}

pub(super) fn pixels(
    texture: &wgpu::Texture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    bytes(texture, device, queue, 4)
}

/// 64²专项附件回读；RGBA8/16F/32F行宽都是256字节对齐，无额外行填充。
pub(super) fn bytes(
    texture: &wgpu::Texture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pixel_bytes: u32,
) -> Vec<u8> {
    assert!(matches!(pixel_bytes, 4 | 8 | 16));
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("GPU regression image readback"),
        size: u64::from(64 * 64 * pixel_bytes),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(64 * pixel_bytes),
                rows_per_image: Some(64),
            },
        },
        wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
    );
    let (sender, receiver) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
        sender.send(result).unwrap();
    });
    queue.submit([encoder.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    receiver
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    let result = buffer.slice(..).get_mapped_range().to_vec();
    buffer.unmap();
    result
}

#[test]
#[ignore = "真实 GPU：Delta 位姿/法线/选择的颜色附件与完整装配逐字节对照"]
fn delta_and_full_assembly_produce_identical_images() {
    use crate::canvas_wgpu::scene::gpu_scene::TABLE_STRIDES;
    let (device, queue) = device(false);
    for mode in [
        crate::canvas_scene::CanvasGizmoMode::Hidden,
        crate::canvas_scene::CanvasGizmoMode::Move,
    ] {
        let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
        renderer.set_gizmo_mode(mode);
        let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
        object.selected = mode != crate::canvas_scene::CanvasGizmoMode::Hidden;
        renderer.replace_scene(CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        });
        let initial = pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue,
        );
        let base_revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates: vec![CanvasInstanceUpdate {
                    object_id: "part".into(),
                    position: Some([0.2, 0.1, 0.0]),
                    rotation_degrees: Some([10.0, 20.0, 5.0]),
                    scale: Some([1.0, 2.0, 0.5]),
                    selected: Some(true),
                    material_surface: None,
                    hovered: None,
                    layers: None,
                    lighting_layers: None,
                    shadow_caster_policy: None,
                }],
            })
            .unwrap();
        let incremental = pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue,
        );
        assert_ne!(initial, incremental, "Delta 必须被 GPU 实际绘制消费");
        assert!(!renderer.diagnostics().scene_mesh_rebuilt);
        assert_eq!(renderer.diagnostics().uploaded_vertex_bytes, 0);
        assert_eq!(
            renderer.diagnostics().uploaded_instance_bytes,
            if mode == crate::canvas_scene::CanvasGizmoMode::Hidden {
                // 隐藏工具时，业务对象同时更新位姿和选中标志。
                TABLE_STRIDES[0] + TABLE_STRIDES[3]
            } else {
                // 已选中时只移动物体和工具，两条变换都要写入。
                2 * TABLE_STRIDES[0]
            }
        );
        renderer.scene.instance_cache.invalidate();
        renderer.scene_dirty = true;
        let reference = pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue,
        );
        assert!(renderer.diagnostics().scene_mesh_rebuilt);
        save(&format!("delta-{mode:?}-incremental"), "rgba", &incremental);
        save(&format!("delta-{mode:?}-full"), "rgba", &reference);
        assert_eq!(incremental, reference, "局部更新不得偏离完整场景装配的图像");
    }
}
