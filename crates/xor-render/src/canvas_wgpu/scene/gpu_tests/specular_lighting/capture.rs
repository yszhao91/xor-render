//! 共同封套中的实际HDR和同帧public Surface副本；不通过raw LastTargets冒充immutable output。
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
            label: Some("E77 same-frame immutable base N/r"),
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
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> Capture {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E77 real specular consumers"));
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
            requests,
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
    let read = |t: &wgpu::Texture, bpp| {
        super::super::target_budget::support::read(t, bpp, context.device(), context.queue())
    };
    let c = Capture {
        rgba: read(&output, 4),
        hdr: read(&hdr, 8),
        normal: read(consumer.normal.as_ref().unwrap(), 8),
    };
    for (extension, bytes) in [
        ("rgba", &c.rgba),
        ("hdr16f", &c.hdr),
        ("normal16f", &c.normal),
    ] {
        super::super::image::save(label, extension, bytes);
    }
    super::super::image::save(label,"json",&serde_json::to_vec_pretty(&serde_json::json!({"submission":receipt.sequence(),"diagnostics":renderer.diagnostics(),"requests":format!("{:?}",requests),"device":format!("{:?}",context.adapter().get_info())})).unwrap());
    for bytes in [&c.hdr, &c.normal] {
        assert!(super::super::normal_moments::oracle::pixels(bytes)
            .iter()
            .flatten()
            .all(|v| v.is_finite()));
    }
    assert!(super::super::normal_moments::oracle::pixels(&c.normal)
        .iter()
        .any(|p| p[3] > 0.));
    c
}
pub(super) fn equal(a: &Capture, b: &Capture) {
    assert_eq!(a.rgba, b.rgba);
    assert_eq!(a.hdr, b.hdr);
    assert_eq!(a.normal, b.normal);
}
pub(super) fn commands(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<xor_gpu::GpuFrameCommands, CanvasRenderError> {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E77 immutable owner lifecycle"));
    renderer.render_frame(
        &mut frame,
        WgpuCanvasAttachments {
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: EXTENT[0],
            height: EXTENT[1],
            sample_count: 1,
        },
        requests,
    )?;
    Ok(frame.finish())
}
