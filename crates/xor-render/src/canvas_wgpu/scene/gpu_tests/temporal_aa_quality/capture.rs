//! 工厂封套编码→唯一提交→只读回读；所有原件在断言前持久化。
use super::*;

#[derive(Default)]
struct Consumer {
    textures: [Option<wgpu::Texture>; 3],
}
impl WgpuCanvasOutputConsumer for Consumer {
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        for output in outputs {
            for (i, source) in [
                output.depth_texture(),
                output.object_id_texture(),
                output.motion_vectors_texture(),
            ]
            .into_iter()
            .enumerate()
            {
                if self.textures[i].is_none() {
                    self.textures[i] = source.map(|t| copy(device, encoder, t));
                }
            }
        }
    }
}
fn copy(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::Texture,
) -> wgpu::Texture {
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("E69同编码器不可变原件"),
        size: source.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: source.format(),
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    encoder.copy_texture_to_texture(
        source.as_image_copy(),
        target.as_image_copy(),
        source.size(),
    );
    target
}
pub(super) struct Pending {
    frame: GpuFrameEncoder,
    extent: [u32; 2],
    output: wgpu::Texture,
    current: wgpu::Texture,
    candidate: wgpu::Texture,
    auxiliary: Consumer,
    predicted: Option<wgpu::Texture>,
    reactive: Option<wgpu::Texture>,
    samples: Option<wgpu::Texture>,
}
pub(super) struct Capture {
    pub extent: [u32; 2],
    pub rgba: Vec<u8>,
    pub current: Vec<u8>,
    pub candidate: Vec<u8>,
    pub depth: Vec<u8>,
    pub id: Vec<u8>,
    pub motion: Vec<u8>,
    pub predicted: Vec<u8>,
    pub reactive: Vec<u8>,
    pub samples: Vec<u8>,
    pub submission: u64,
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Pending {
    let device = context.device();
    let output = super::super::target_budget::support::texture(device, FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E69真实品质提交"));
    let mut auxiliary = Consumer::default();
    renderer
        .render_frame_with_outputs(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: extent[0],
                height: extent[1],
                sample_count: 1,
            },
            requests,
            &mut auxiliary,
        )
        .unwrap();
    let targets = renderer.scene.targets.as_ref().unwrap();
    let probe = |encoder: &mut wgpu::CommandEncoder, source| {
        super::super::target_budget::probe::draw(device, encoder, source, extent, false)
    };
    let current = probe(frame.encoder_mut(), &targets.hdr);
    // participant已移交工厂帧；从实际TAA BG owner借候选，绝不读取已取走的pending。
    let candidate_view = renderer
        .scene
        .temporal_aa
        .test_color_inputs()
        .map_or(&targets.hdr, |bindings| bindings.candidate_color().1);
    let candidate = probe(frame.encoder_mut(), candidate_view);
    let predicted = targets
        .auxiliary
        .as_ref()
        .and_then(|a| a.predicted_previous_depth())
        .map(|(t, _)| copy(device, frame.encoder_mut(), t));
    let reactive = targets
        .reactive_texture()
        .map(|t| copy(device, frame.encoder_mut(), t));
    let samples = targets
        .reactive_views()
        .filter(|v| v.sample_count == 4)
        .map(|v| reactive::probe(device, frame.encoder_mut(), v.source, extent));
    Pending {
        frame,
        extent,
        output,
        current,
        candidate,
        auxiliary,
        predicted,
        reactive,
        samples,
    }
}
pub(super) fn submit(pending: Pending, context: &Arc<GpuContext>, label: &str) -> Capture {
    let submission = context.submit_frame(pending.frame.finish()).unwrap();
    let read = |t: &wgpu::Texture, bpp| {
        super::super::target_budget::support::read(t, bpp, context.device(), context.queue())
    };
    let optional =
        |t: &Option<wgpu::Texture>, bpp| t.as_ref().map_or_else(Vec::new, |t| read(t, bpp));
    let capture = Capture {
        extent: pending.extent,
        rgba: read(&pending.output, 4),
        current: read(&pending.current, 8),
        candidate: read(&pending.candidate, 8),
        depth: optional(&pending.auxiliary.textures[0], 4),
        id: optional(&pending.auxiliary.textures[1], 4),
        motion: optional(&pending.auxiliary.textures[2], 8),
        predicted: optional(&pending.predicted, 4),
        reactive: optional(&pending.reactive, 1),
        samples: optional(&pending.samples, 8),
        submission: submission.sequence(),
    };
    evidence::save(label, &capture);
    oracle::finite(&capture.current);
    oracle::finite(&capture.candidate);
    capture
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
    label: &str,
) -> Capture {
    submit(encode(renderer, context, extent, requests), context, label)
}
