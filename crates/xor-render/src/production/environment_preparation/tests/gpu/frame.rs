//! 实际Command提交/回读；每次都渲染原生产视图，不替换targets或生产Shader。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest},
    canvas_wgpu::WgpuCanvasTarget,
};
use std::time::Duration;

pub(super) fn wait(device: &wgpu::Device) {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    has_views: bool,
) -> Vec<u8> {
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("E40真实Canvas输出"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: support::FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let requests = [RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "e40-actual-canvas".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }];
    renderer
        .render(
            WgpuCanvasTarget {
                device,
                queue,
                encoder: &mut encoder,
                color_view: &view,
                resolve_target: None,
                format: support::FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            if has_views { &requests } else { &[] },
        )
        .unwrap();
    queue.submit([encoder.finish()]);
    wait(device);
    readback::bytes(&output, 0, 0, 4, device, queue)
}
pub(super) fn ready(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    asset: &RenderEnvironmentAsset,
    label: &str,
) -> Vec<u8> {
    let mut events = Vec::new();
    for index in 0..512 {
        let output = draw(renderer, device, queue, true);
        let diagnostics = renderer.diagnostics().environment.clone();
        assert!(diagnostics.supported_sampling && diagnostics.supported_cook);
        assert_eq!(diagnostics.cook_algorithm_revision, Some(2));
        let lanes = if device.limits().max_compute_workgroup_storage_size >= 1024
            && device.limits().max_compute_workgroups_per_dimension >= 32
        {
            64
        } else {
            1
        };
        assert_eq!(diagnostics.cook_diffuse_lanes_per_output, Some(lanes));
        let done = if let Some(update) = &diagnostics.update {
            assert!(diagnostics.evaluation_count <= 4_194_304);
            assert!(
                update
                    .source_new_bytes
                    .checked_add(update.source_replayed_bytes)
                    .unwrap()
                    <= 8_388_608
            );
            diagnostics.ready
                && update.candidate.is_none()
                && update.active.as_ref().is_some_and(|source| {
                    source.revision == asset.revision() && source.content_id == asset.content_id()
                })
        } else {
            diagnostics.ready && !diagnostics.cook_required
        };
        events.push(serde_json::json!({"frame":index,"environment":diagnostics}));
        if done {
            support::report(
                label,
                serde_json::json!({"source":source::SOURCE_SHA,"events":events,"complete":true}),
            );
            support::save(label, "rgba", &output);
            assert!(renderer.diagnostics().work.indexed_draw_calls > 0);
            assert!(renderer.diagnostics().work.submitted_triangles > 1);
            return output;
        }
    }
    support::report(label, serde_json::json!({"events":events,"complete":false}));
    panic!("512个真实提交后未完成，不得把CPU结果或超时称GPU Ready");
}
