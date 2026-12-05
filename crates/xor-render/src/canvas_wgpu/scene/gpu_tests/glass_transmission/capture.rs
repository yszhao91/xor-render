//! 同宿主封套保存原HDR与公开Surface，先落证据再判断，不读可复用旧帧。
use super::*;
#[derive(Default)]
struct Consumer {
    normal: Option<wgpu::Texture>,
    id: Option<wgpu::Texture>,
}
impl WgpuCanvasOutputConsumer for Consumer {
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        if outputs.is_empty() {
            return;
        }
        let copy = |source: &wgpu::Texture, encoder: &mut wgpu::CommandEncoder| {
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("E78同帧独立Surface捕获"),
                size: source.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: source.format(),
                usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            encoder.copy_texture_to_texture(
                source.as_image_copy(),
                target.as_image_copy(),
                source.size(),
            );
            target
        };
        self.normal = Some(copy(
            outputs[0].normal_roughness_texture().unwrap(),
            encoder,
        ));
        self.id = Some(copy(outputs[0].object_id_texture().unwrap(), encoder));
    }
}
#[derive(Debug, PartialEq)]
pub(super) struct Capture {
    pub rgba: Vec<u8>,
    pub hdr: Vec<u8>,
    pub normal: Vec<u8>,
    pub id: Vec<u8>,
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<xor_gpu::GpuFrameCommands, CanvasRenderError> {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E78生命周期"));
    renderer.render_frame(&mut frame, attachments(&view), requests)?;
    Ok(frame.finish())
}
fn attachments(view: &wgpu::TextureView) -> WgpuCanvasAttachments<'_> {
    WgpuCanvasAttachments {
        color_view: view,
        resolve_target: None,
        format: FORMAT,
        width: EXTENT[0],
        height: EXTENT[1],
        sample_count: 1,
    }
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> Capture {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E78真实透射捕获"));
    let mut consumer = Consumer::default();
    renderer
        .render_frame_with_outputs(&mut frame, attachments(&view), requests, &mut consumer)
        .unwrap();
    let hdr = super::super::target_budget::probe::draw(
        context.device(),
        frame.encoder_mut(),
        &renderer.scene.targets.as_ref().unwrap().hdr,
        EXTENT,
        false,
    );
    let receipt = context.submit_frame(frame.finish()).unwrap();
    let read = |texture: &wgpu::Texture, bpp| {
        super::super::target_budget::support::read(texture, bpp, context.device(), context.queue())
    };
    let result = Capture {
        rgba: read(&output, 4),
        hdr: read(&hdr, 8),
        normal: read(consumer.normal.as_ref().unwrap(), 8),
        id: read(consumer.id.as_ref().unwrap(), 4),
    };
    let metadata=serde_json::to_vec(&serde_json::json!({"extent":EXTENT,"submission":receipt.sequence(),"diagnostics":renderer.diagnostics()})).unwrap();
    let mut evidence = b"XORGLA01".to_vec();
    evidence.extend((metadata.len() as u64).to_le_bytes());
    evidence.extend(metadata);
    for bytes in [&result.rgba, &result.hdr, &result.normal, &result.id] {
        evidence.extend(bytes);
    }
    super::super::image::save(label, "glass", &evidence);
    assert!(super::super::normal_moments::oracle::pixels(&result.hdr)
        .iter()
        .flatten()
        .all(|v| v.is_finite()));
    result
}
pub(super) fn center(bytes: &[u8]) -> [f64; 4] {
    super::super::normal_moments::oracle::pixels(bytes)
        [(EXTENT[1] / 2 * EXTENT[0] + EXTENT[0] / 2) as usize]
}
pub(super) fn equal(a: &Capture, b: &Capture) {
    assert_eq!(a.rgba, b.rgba);
    assert_eq!(a.hdr, b.hdr);
    assert_eq!(a.normal, b.normal);
    assert_eq!(a.id, b.id);
}
