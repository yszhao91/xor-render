//! 同 renderer 多个编码帧延迟提交，必须保留每帧的材质/变换/相机快照。

use super::*;
use crate::canvas_scene::{CanvasCameraCommand, CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::canvas_wgpu::scene::materials::MaterialParameters;

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::Texture, wgpu::CommandEncoder) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("delayed-submit frame output"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer
        .render(
            WgpuCanvasTarget {
                device,
                queue,
                encoder: &mut encoder,
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                view_camera: None,
                id: "delayed-submit".into(),
                rect: PhysicalCanvasRect::new(0, 0, 64, 64),
                profile: RenderCanvasProfile::Scene3D,
                clear_color: [0.0, 0.0, 0.0, 1.0],
            }],
        )
        .unwrap();
    (texture, encoder)
}

#[test]
#[ignore = "真实 GPU：两帧先编码后提交，保留各自数值、位姿与相机图像"]
fn delayed_submission_keeps_each_encoded_frame_snapshot() {
    let (device, queue) = device(false);
    check_snapshots(&device, &queue, false, false);
    // 满足最小行的 Storage 表也要在延迟帧内扩容。
    check_snapshots(&device, &queue, true, false);
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    check_snapshots(&device, &queue, false, false);
    check_snapshots(&device, &queue, true, false);
}

pub(super) fn check_snapshots(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    structure: bool,
    spatial: bool,
) {
    let mut renderer = WgpuCanvasRenderer::with_config(
        device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: spatial,
            ..Default::default()
        },
    );
    let mut reference = WgpuCanvasRenderer::new(device, FORMAT, 1);
    let base = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    renderer.set_scene(&base);
    reference.set_scene(&base);
    let camera_a = reference.camera_state();
    let mut camera_b = camera_a;
    camera_b.position[0] += 1.5;
    let mut snapshots = Vec::new();
    for (index, camera) in [camera_a, camera_b]
        .into_iter()
        .cycle()
        .take(if spatial { 3 } else { 2 })
        .enumerate()
    {
        let mut scene = base.clone();
        scene.objects[0].position[0] = if index == 0 { -0.4 } else { 0.4 };
        scene.objects[0].material.inline_surface.unlit = true;
        scene.objects[0].material.inline_surface.base_color = if index == 0 {
            [1.0, 0.02, 0.02, 1.0]
        } else {
            [0.02, 0.02, 1.0, 1.0]
        };
        if structure {
            for i in 0..index + 2 {
                let mut object =
                    CanvasSceneObject::new(format!("extra-{i}"), CanvasSceneShape::Cube);
                object.position = [i as f32 - 0.5, 1.3, 0.0];
                scene.objects.push(object);
            }
        }
        reference.set_scene(&scene);
        reference.apply_camera_command(&CanvasCameraCommand::SetView(camera));
        let expected =
            super::image::pixels(&render_frame(&mut reference, device, queue), device, queue);
        snapshots.push((scene, camera, expected));
    }
    assert_ne!(snapshots[0].2, snapshots[1].2);
    render_frame(&mut renderer, device, queue);
    let mut pending = Vec::new();
    for (scene, camera, _) in &snapshots {
        let object = &scene.objects[0];
        let base_revision = renderer.scene_revision();
        if structure {
            renderer.set_scene(scene);
        } else {
            renderer
                .apply_instance_delta(&CanvasInstanceDelta {
                    base_revision,
                    revision: base_revision + 1,
                    updates: vec![CanvasInstanceUpdate {
                        object_id: "part".into(),
                        position: Some(object.position),
                        material_surface: Some(object.material.inline_surface.clone()),
                        ..Default::default()
                    }],
                })
                .unwrap();
        }
        renderer.apply_camera_command(&CanvasCameraCommand::SetView(*camera));
        pending.push(encode(&mut renderer, device, queue));
    }
    let (textures, encoders): (Vec<_>, Vec<_>) = pending.into_iter().unzip();
    queue.submit(encoders.into_iter().map(wgpu::CommandEncoder::finish));
    for (index, (texture, snapshot)) in textures.iter().zip(&snapshots).enumerate() {
        assert!(
            super::image::pixels(texture, device, queue) == snapshot.2,
            "第 {index} 帧必须保留自己的空间节点、材质、位姿和相机"
        );
    }
}

#[test]
#[ignore = "真实 GPU：丢弃先前上传帧，后续帧保留完整与增量真值"]
fn discarding_an_encoded_upload_preserves_later_frame_truth() {
    let (device, queue) = device(false);
    for discard_before_encoding in [true, false] {
        let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
        let mut scene = CanvasSceneSnapshot {
            objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
            ..Default::default()
        };
        scene.objects[0].material.inline_surface.base_color = [1.0, 0.1, 0.02, 1.0];
        scene.objects[0].material.inline_surface.unlit = true;
        renderer.set_scene(&scene);
        let mut discarded = Some(encode(&mut renderer, &device, &queue).1);
        if discard_before_encoding {
            drop(discarded.take());
        }
        let base_revision = renderer.scene_revision();
        scene.objects[0].position[0] = 0.5;
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates: vec![CanvasInstanceUpdate {
                    object_id: "part".into(),
                    position: Some(scene.objects[0].position),
                    ..Default::default()
                }],
            })
            .unwrap();
        let (texture, encoder) = encode(&mut renderer, &device, &queue);
        drop(discarded);
        queue.submit([encoder.finish()]);
        let actual = super::image::pixels(&texture, &device, &queue);
        let mut reference = WgpuCanvasRenderer::new(&device, FORMAT, 1);
        reference.set_scene(&scene);
        let expected = super::image::pixels(
            &render_frame(&mut reference, &device, &queue),
            &device,
            &queue,
        );
        assert!(
            actual == expected,
            "丢弃上传帧不能让后续帧依赖未发生的 GPU 写入"
        );
    }
    // 共享参数表已驻留：A 拆分材质并扩容，B 只改位姿。A 的旧表复制同样必须重放。
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut scene = CanvasSceneSnapshot {
        objects: ["part", "unchanged"]
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Cube);
                object.position[0] = i as f32 * 1.6 - 0.8;
                object
            })
            .collect(),
        ..Default::default()
    };
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    scene.objects[0].material.inline_surface.base_color = [1.0, 0.0, 0.0, 1.0];
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                material_surface: Some(scene.objects[0].material.inline_surface.clone()),
                ..Default::default()
            }],
        })
        .unwrap();
    let (_, discarded) = encode(&mut renderer, &device, &queue);
    assert_eq!(
        renderer.diagnostics().copied_material_parameter_bytes,
        MaterialParameters::BYTE_SIZE
    );
    scene.objects[0].position[1] = 0.3;
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "part".into(),
                position: Some(scene.objects[0].position),
                ..Default::default()
            }],
        })
        .unwrap();
    let (texture, later) = encode(&mut renderer, &device, &queue);
    drop(discarded);
    queue.submit([later.finish()]);
    let mut reference = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    reference.set_scene(&scene);
    let expected = super::image::pixels(
        &render_frame(&mut reference, &device, &queue),
        &device,
        &queue,
    );
    assert!(
        super::image::pixels(&texture, &device, &queue) == expected,
        "扩容旧数据复制必须跟随补丁重放"
    );
}
