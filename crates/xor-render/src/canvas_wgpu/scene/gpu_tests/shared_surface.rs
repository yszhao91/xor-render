//! 公共同帧输出的真实GPU验收；不替换生产附件或用CPU模拟填充附件。
use super::*;
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_scene::{CanvasGizmoMode, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::{
        CanvasObjectIdQuery, CanvasSurfaceOutputMetadata, WgpuCanvasOutputConsumer,
        WgpuCanvasSurfaceOutput,
    },
    production::{RenderAlphaMode, RenderAssetSnapshot, SceneMsaaMode},
};
use std::sync::Arc;
mod budget;
mod correctness;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod fixture;
mod io;
mod lifecycle;

pub(super) const EXTENT: [u32; 2] = [96, 48];
pub(super) const ALL: CanvasAuxiliaryOutputs = CanvasAuxiliaryOutputs {
    motion_vectors: false,
    depth: true,
    normal_roughness: true,
    object_id: true,
};

pub(super) struct CopiedOutputs {
    pub metadata: CanvasSurfaceOutputMetadata,
    pub depth: Option<wgpu::Texture>,
    pub normal: Option<wgpu::Texture>,
    pub id: Option<wgpu::Texture>,
}

#[derive(Default)]
pub(super) struct Consumer {
    pub copies: Vec<CopiedOutputs>,
    pub queries: Vec<CanvasObjectIdQuery>,
}
impl WgpuCanvasOutputConsumer for Consumer {
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        for output in outputs {
            self.copies.push(CopiedOutputs {
                metadata: output.metadata.clone(),
                depth: output
                    .depth_texture()
                    .map(|source| io::copy(device, encoder, source)),
                normal: output
                    .normal_roughness_texture()
                    .map(|source| io::copy(device, encoder, source)),
                id: output
                    .object_id_texture()
                    .map(|source| io::copy(device, encoder, source)),
            });
            if output.metadata.requested.object_id {
                let rect = output.metadata.rect;
                for dx in [rect.width / 4, rect.width * 3 / 4] {
                    self.queries.push(
                        output
                            .encode_object_id_query(
                                device,
                                encoder,
                                [rect.x + dx, rect.y + rect.height / 2],
                            )
                            .unwrap(),
                    );
                }
                assert!(output
                    .encode_object_id_query(device, encoder, [rect.x + rect.width, rect.y])
                    .is_err());
            }
        }
    }
}

pub(super) struct Encoded {
    pub encoder: wgpu::CommandEncoder,
    pub output: wgpu::Texture,
    pub consumer: Consumer,
}
pub(super) type ReadbackView = (
    CanvasSurfaceOutputMetadata,
    Vec<f32>,
    Vec<[f32; 4]>,
    Vec<u32>,
);
pub(super) type CapturedFrame = (
    Vec<u8>,
    Vec<ReadbackView>,
    Vec<crate::canvas_wgpu::CanvasObjectIdHit>,
);

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Result<Encoded, crate::canvas_wgpu::CanvasRenderError> {
    encode_metadata(renderer, context, extent, extent, requests)
}
pub(super) fn encode_metadata(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    extent: [u32; 2],
    metadata_extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Result<Encoded, crate::canvas_wgpu::CanvasRenderError> {
    let device = context.device();
    let output = super::target_budget::support::texture(device, FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut consumer = Consumer::default();
    renderer.render_with_context_and_outputs(
        context,
        WgpuCanvasTarget {
            device,
            queue: context.queue(),
            encoder: &mut encoder,
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: metadata_extent[0],
            height: metadata_extent[1],
            sample_count: 1,
        },
        requests,
        &mut consumer,
    )?;
    Ok(Encoded {
        encoder,
        output,
        consumer,
    })
}

pub(super) fn submit(
    encoded: Encoded,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) -> CapturedFrame {
    context.queue().submit([encoded.encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    let query_count = encoded.consumer.queries.len();
    for query in encoded.consumer.queries {
        let sender = tx.clone();
        query.read_async(move |hit| {
            sender.send(hit).unwrap();
        });
    }
    super::target_budget::support::wait(context.device());
    let hits = (0..query_count)
        .map(|_| rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap())
        .collect();
    let output =
        super::target_budget::support::read(&encoded.output, 4, context.device(), context.queue());
    super::image::save(label, "rgba", &output);
    let copied = encoded
        .consumer
        .copies
        .into_iter()
        .enumerate()
        .map(|(index, copies)| {
            let read = |texture: Option<wgpu::Texture>, bytes, suffix| {
                texture.map_or_else(Vec::new, |texture| {
                    let data = super::target_budget::support::read(
                        &texture,
                        bytes,
                        context.device(),
                        context.queue(),
                    );
                    super::image::save(&format!("{label}-view{index}-{suffix}"), "bin", &data);
                    data
                })
            };
            let depth = read(copies.depth, 4, "depth")
                .as_chunks::<4>()
                .0
                .iter()
                .map(|word| f32::from_le_bytes(*word))
                .collect();
            let normal = read(copies.normal, 8, "normal")
                .as_chunks::<8>()
                .0
                .iter()
                .map(|pixel| {
                    std::array::from_fn(|i| {
                        super::hdr_probe::half(u16::from_le_bytes([pixel[i * 2], pixel[i * 2 + 1]]))
                            as f32
                    })
                })
                .collect();
            let id = read(copies.id, 4, "id")
                .as_chunks::<4>()
                .0
                .iter()
                .map(|word| u32::from_le_bytes(*word))
                .collect();
            (copies.metadata, depth, normal, id)
        })
        .collect();
    (output, copied, hits)
}
