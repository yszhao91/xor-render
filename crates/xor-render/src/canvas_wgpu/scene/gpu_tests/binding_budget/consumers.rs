//! 各项调用真实生产编码器；不调用retain来伪造消费者。
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Consumer {
    M1Depth,
    Selection,
}

impl Consumer {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::M1Depth => "m1-depth",
            Self::Selection => "selection",
        }
    }
    pub(super) fn retained_bytes(self, capacities: &[u64]) -> u64 {
        match self {
            Self::M1Depth => capacities[..4].iter().sum(),
            Self::Selection => capacities[2..].iter().sum(),
        }
    }
}

pub(super) struct ReadCommand {
    pub(super) command: wgpu::CommandBuffer,
    pub(super) output: wgpu::Texture,
}

pub(super) fn record(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    consumer: Consumer,
) -> ReadCommand {
    let output = frame::texture(device, FORMAT, [64, 64]);
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let requests = [frame::request([64, 64])];
    let views = super::super::view_plan::resolve(renderer, &requests, [64, 64]);
    let mut uploads = renderer.upload_pool.begin(device).unwrap();
    assert!(!uploads.scene_rebuild_required);
    let work = {
        let mut target = WgpuCanvasTarget {
            device,
            queue,
            encoder: &mut encoder,
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: 64,
            height: 64,
            sample_count: 1,
        };
        match consumer {
            Consumer::M1Depth => {
                renderer
                    .scene
                    .encode_occlusion_depth(&mut target, &mut uploads, &views)
            }
            Consumer::Selection => renderer
                .scene
                .encode_occlusion_selection(&mut target, &mut uploads),
        }
    };
    match consumer {
        Consumer::Selection => assert_eq!(work.compute_dispatches, 2),
        Consumer::M1Depth => assert!(work.indirect_indexed_draw_calls > 0),
    }
    assert_eq!(
        uploads.bytes, 0,
        "隔离消费者不得上传对象表，否则Copy journal会掩盖Read遗漏"
    );
    uploads.finish(&mut encoder);
    drop(uploads);
    ReadCommand {
        command: encoder.finish(),
        output,
    }
}
