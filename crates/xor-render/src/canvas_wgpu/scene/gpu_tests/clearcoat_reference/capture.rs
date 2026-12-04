//! 原共同FrameEncoder封套内捕获实际HDR/Surface；先保存原件，再断言。
use super::*;
#[derive(Default)]
struct Consumer {
    normal: Option<wgpu::Texture>,
}
impl WgpuCanvasOutputConsumer for Consumer {
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        let source = outputs[0].normal_roughness_texture().unwrap();
        let copy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("E75 immutable normal observation"),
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
            copy.as_image_copy(),
            source.size(),
        );
        self.normal = Some(copy);
    }
}
#[derive(Debug, PartialEq)]
pub(super) struct Capture {
    pub rgba: Vec<u8>,
    pub hdr: Vec<u8>,
    pub normal: Vec<u8>,
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Capture {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E75 original layer reference"));
    let mut consumer = Consumer::default();
    renderer
        .render_frame_with_outputs(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: EXTENT[0],
                height: EXTENT[1],
                sample_count: 1,
            },
            &[fixture::request()],
            &mut consumer,
        )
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
    };
    let metadata = serde_json::to_vec(&serde_json::json!({"extent":EXTENT,
        "submission":receipt.sequence(),"diagnostics":renderer.diagnostics(),
        "rgba_bytes":result.rgba.len(),"hdr_bytes":result.hdr.len(),"normal_bytes":result.normal.len()})).unwrap();
    let mut raw = b"XORCOA01".to_vec();
    raw.extend_from_slice(&(metadata.len() as u64).to_le_bytes());
    raw.extend(metadata);
    raw.extend(&result.rgba);
    raw.extend(&result.hdr);
    raw.extend(&result.normal);
    super::super::image::save(label, "clearcoat-reference", &raw);
    result
}
