//! 同共同提交复制真正HDR/Surface；原件先保存，再作数学或图像断言。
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
            label: Some("E72 immutable normal roughness observation"),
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
pub(in crate::canvas_wgpu::scene::gpu_tests) struct Capture {
    pub rgba: Vec<u8>,
    pub hdr: Vec<u8>,
    pub normal: Vec<u8>,
    pub extent: [u32; 2],
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    request: &RenderCanvasRequest,
    label: &str,
) -> Capture {
    let extent = [request.rect.width, request.rect.height];
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E72 actual normal moments"));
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
    super::super::image::save(label, "rgba", &capture.rgba);
    super::super::image::save(label, "rgba16f", &capture.hdr);
    super::super::image::save(label, "normal16f", &capture.normal);
    json(
        label,
        serde_json::json!({"extent":extent,"submission":receipt.sequence(),
        "device_limits":format!("{:?}",context.device().limits()),"config":format!("{:?}",renderer.scene.config),
        "diagnostics":renderer.diagnostics()}),
    );
    for bytes in [&capture.hdr, &capture.normal] {
        assert!(oracle::pixels(bytes)
            .iter()
            .flatten()
            .all(|v| v.is_finite()));
    }
    assert!(oracle::pixels(&capture.normal).iter().any(|p| p[3] > 0.));
    capture
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn equal(actual: &Capture, reference: &Capture) {
    assert_eq!(actual.rgba, reference.rgba, "兼容路线RGBA逐字节不变");
    assert_eq!(actual.hdr, reference.hdr, "兼容路线HDR逐字节不变");
    assert_eq!(
        actual.normal, reference.normal,
        "兼容路线实际N/roughness逐字节不变"
    );
}
