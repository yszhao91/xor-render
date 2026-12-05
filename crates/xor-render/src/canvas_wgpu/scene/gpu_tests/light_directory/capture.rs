//! 通过原公开同帧回调复制Surface；HDR读取正式附件，不换生产Targets。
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
        if self.normal.is_some() || outputs.is_empty() {
            return;
        }
        let source = outputs[0].normal_roughness_texture().unwrap();
        let copy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("E76 same-frame base Surface observation"),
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
pub(super) struct Pending {
    pub commands: xor_gpu::GpuFrameCommands,
    pub output: wgpu::Texture,
    pub hdr: Option<wgpu::Texture>,
    pub normal: Option<wgpu::Texture>,
}
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Capture {
    pub rgba: Vec<u8>,
    pub hdr: Vec<u8>,
    pub normal: Vec<u8>,
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Pending {
    try_encode(renderer, context, requests).unwrap()
}
pub(super) fn try_encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, [64, 64]);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E76 actual lighting same-frame encoding"));
    let mut consumer = Consumer::default();
    renderer.render_frame_with_outputs(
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
        &mut consumer,
    )?;
    let hdr = (!requests.is_empty()).then(|| {
        super::super::target_budget::probe::draw(
            context.device(),
            frame.encoder_mut(),
            &renderer.scene.targets.as_ref().unwrap().hdr,
            [64, 64],
            false,
        )
    });
    Ok(Pending {
        commands: frame.finish(),
        output,
        hdr,
        normal: consumer.normal,
    })
}
impl Pending {
    pub fn submit(self, context: &Arc<GpuContext>, label: &str) -> Capture {
        context.submit_frame(self.commands).unwrap();
        read(context, self.output, self.hdr, self.normal, label)
    }
}
pub(super) fn read(
    context: &Arc<GpuContext>,
    output: wgpu::Texture,
    hdr: Option<wgpu::Texture>,
    normal: Option<wgpu::Texture>,
    label: &str,
) -> Capture {
    let read = |texture: &wgpu::Texture, bytes| {
        super::super::target_budget::support::read(
            texture,
            bytes,
            context.device(),
            context.queue(),
        )
    };
    let result = Capture {
        rgba: read(&output, 4),
        hdr: hdr.as_ref().map_or_else(Vec::new, |t| read(t, 8)),
        normal: normal.as_ref().map_or_else(Vec::new, |t| read(t, 8)),
    };
    super::super::image::save(label, "rgba", &result.rgba);
    super::super::image::save(label, "rgba16f", &result.hdr);
    super::super::image::save(label, "normal16f", &result.normal);
    for bytes in [&result.hdr, &result.normal] {
        assert!(super::super::normal_moments::oracle::pixels(bytes)
            .iter()
            .flatten()
            .all(|v| v.is_finite()));
    }
    if !result.normal.is_empty() {
        assert!(super::super::normal_moments::oracle::pixels(&result.normal)
            .iter()
            .any(|p| p[3] > 0.));
    }
    result
}
