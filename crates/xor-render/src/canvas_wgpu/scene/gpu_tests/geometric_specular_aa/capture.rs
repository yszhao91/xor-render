//! 同实际提交封套复制真正HDR和normalRoughness，先保存raw再断言。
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
            label: Some("E70 immutable surface observation"),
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
pub(super) struct Capture {
    pub rgba: Vec<u8>,
    pub hdr: Vec<u8>,
    pub normal: Vec<u8>,
    pub extent: [u32; 2],
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    request: &RenderCanvasRequest,
    label: &str,
) -> Capture {
    let extent = [request.rect.width, request.rect.height];
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E70 specular quality"));
    let mut consumer = Consumer::default();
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
            std::slice::from_ref(request),
            &mut consumer,
        )
        .unwrap();
    let hdr = super::super::target_budget::probe::draw(
        context.device(),
        frame.encoder_mut(),
        &renderer.scene.targets.as_ref().unwrap().hdr,
        extent,
        false,
    );
    let receipt = context.submit_frame(frame.finish()).unwrap();
    let read = |texture: &wgpu::Texture, bytes| {
        super::super::target_budget::support::read(
            texture,
            bytes,
            context.device(),
            context.queue(),
        )
    };
    let capture = Capture {
        rgba: read(&output, 4),
        hdr: read(&hdr, 8),
        normal: read(consumer.normal.as_ref().unwrap(), 8),
        extent,
    };
    let metadata = serde_json::to_vec(&serde_json::json!({"extent":extent,
        "submission":receipt.sequence(),"rgba_bytes":capture.rgba.len(),"hdr_bytes":capture.hdr.len(),
        "normal_bytes":capture.normal.len(),"config":format!("{:?}",renderer.scene.config),
        "diagnostics":renderer.diagnostics()})).unwrap();
    let mut raw = b"XORSPA01".to_vec();
    raw.extend_from_slice(&(metadata.len() as u64).to_le_bytes());
    raw.extend(metadata);
    raw.extend(&capture.rgba);
    raw.extend(&capture.hdr);
    raw.extend(&capture.normal);
    super::super::image::save(label, "specular", &raw);
    assert!(oracle::pixels(&capture.hdr)
        .iter()
        .flatten()
        .all(|v| v.is_finite()));
    assert!(oracle::pixels(&capture.normal)
        .iter()
        .flatten()
        .all(|v| v.is_finite()));
    assert!(oracle::pixels(&capture.normal).iter().any(|p| p[3] > 0.));
    capture
}
pub(super) fn equal(actual: &Capture, reference: &Capture) {
    assert_eq!(
        actual.rgba, reference.rgba,
        "默认/CAD/平面RGBA必须逐字节不变"
    );
    assert_eq!(actual.hdr, reference.hdr, "默认/CAD/平面HDR必须逐字节不变");
    assert_eq!(
        actual.normal, reference.normal,
        "原辅助法线/roughness必须逐字节不变"
    );
}
