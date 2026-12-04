//! 真实Context沿原共同帧提交；旧裸设备路线保留原合同。
use super::super::target_budget::{probe, support};
use super::*;
use crate::canvas_wgpu::WgpuCanvasAttachments;
use std::sync::Arc;

pub(super) enum Pending {
    Legacy(support::Pending),
    Tracked(Box<Tracked>),
}

pub(super) struct Tracked {
    context: Arc<xor_gpu::GpuContext>,
    frame: xor_gpu::GpuFrameEncoder,
    output: wgpu::Texture,
    hdr: wgpu::Texture,
}

pub(super) fn encode(
    r: &mut WgpuCanvasRenderer,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    requests: &[RenderCanvasRequest],
) -> Pending {
    if let Some(context) = r.gpu_context.clone() {
        let output = support::texture(d, FORMAT, [64; 2]);
        let view = output.create_view(&Default::default());
        let mut frame = context.create_frame_encoder(Some("IND05实际共同帧"));
        r.render_frame(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            requests,
        )
        .unwrap();
        let hdr = probe::draw(
            d,
            &mut frame,
            &r.scene.targets.as_ref().unwrap().hdr,
            [64; 2],
            false,
        );
        Pending::Tracked(Box::new(Tracked {
            context,
            frame,
            output,
            hdr,
        }))
    } else {
        let mut p = support::encode_requests(r, d, q, [64; 2], [64; 2], requests).unwrap();
        p.hdr = Some(probe::draw(
            d,
            &mut p.encoder,
            &r.scene.targets.as_ref().unwrap().hdr,
            [64; 2],
            false,
        ));
        Pending::Legacy(p)
    }
}

impl Pending {
    pub(super) fn submit(self, d: &wgpu::Device, q: &wgpu::Queue) -> support::Capture {
        match self {
            Self::Legacy(p) => p.submit(d, q),
            Self::Tracked(p) => {
                let receipt = p.context.submit_frame(p.frame.finish()).unwrap();
                d.poll(wgpu::PollType::Wait {
                    submission_index: Some(receipt.submission_index().clone()),
                    timeout: Some(Duration::from_secs(30)),
                })
                .unwrap();
                support::Capture {
                    output: support::read(&p.output, 4, d, q),
                    hdr: support::read(&p.hdr, 8, d, q),
                }
            }
        }
    }
}
