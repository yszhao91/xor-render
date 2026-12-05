//! 只有工厂封套提交场景；原附件在consumer同encoder复制，保存后再做数值断言。
use super::*;
use xor_gpu::{GpuContext, GpuFrameEncoder};

#[derive(Default)]
struct Consumer {
    metadata: Vec<CanvasSurfaceOutputMetadata>,
    copies: [Option<wgpu::Texture>; 4],
}
impl WgpuCanvasOutputConsumer for Consumer {
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        for output in outputs {
            self.metadata.push(output.metadata.clone());
            for (index, source) in [
                output.depth_texture(),
                output.normal_roughness_texture(),
                output.object_id_texture(),
                output.motion_vectors_texture(),
            ]
            .into_iter()
            .enumerate()
            {
                if self.copies[index].is_none() {
                    self.copies[index] = source.map(|source| copy(device, encoder, source));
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
        label: Some("E68 immutable consumer atlas copy"),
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
pub(in crate::canvas_wgpu::scene::gpu_tests) struct Pending {
    pub(in crate::canvas_wgpu::scene::gpu_tests) frame: GpuFrameEncoder,
    output: wgpu::Texture,
    hdr: wgpu::Texture,
    consumer: Consumer,
    lookup: Arc<[String]>,
}
pub(in crate::canvas_wgpu::scene::gpu_tests) struct Capture {
    pub(in crate::canvas_wgpu::scene::gpu_tests) rgba: Vec<u8>,
    pub(in crate::canvas_wgpu::scene::gpu_tests) hdr: Vec<u8>,
    pub(in crate::canvas_wgpu::scene::gpu_tests) raw: [Vec<u8>; 4],
    pub(in crate::canvas_wgpu::scene::gpu_tests) metadata: Vec<CanvasSurfaceOutputMetadata>,
    pub(in crate::canvas_wgpu::scene::gpu_tests) lookup: Arc<[String]>,
    pub(in crate::canvas_wgpu::scene::gpu_tests) submission: u64,
}
impl Capture {
    pub(in crate::canvas_wgpu::scene::gpu_tests) fn motion(&self, index: usize) -> [f64; 4] {
        std::array::from_fn(|axis| {
            let offset = index * 8 + axis * 2;
            oracle::half(u16::from_le_bytes(
                self.raw[3][offset..offset + 2].try_into().unwrap(),
            ))
        })
    }
    pub(in crate::canvas_wgpu::scene::gpu_tests) fn id(&self, index: usize) -> u32 {
        u32::from_le_bytes(self.raw[2][index * 4..index * 4 + 4].try_into().unwrap())
    }
    pub(in crate::canvas_wgpu::scene::gpu_tests) fn depth(&self, index: usize) -> f32 {
        f32::from_le_bytes(self.raw[0][index * 4..index * 4 + 4].try_into().unwrap())
    }
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let device = context.device();
    let output = super::super::target_budget::support::texture(device, FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E68 tracked motion frame"));
    let mut consumer = Consumer::default();
    renderer.render_frame_with_outputs(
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
    )?;
    let hdr = super::super::target_budget::probe::draw(
        device,
        frame.encoder_mut(),
        &renderer.scene.targets.as_ref().unwrap().hdr,
        EXTENT,
        false,
    );
    let lookup = renderer.scene.surface_identity.as_ref().map_or_else(
        || Arc::from([String::new()]),
        |identity| identity.lookup().clone(),
    );
    Ok(Pending {
        frame,
        output,
        hdr,
        consumer,
        lookup,
    })
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn submit(
    pending: Pending,
    context: &Arc<GpuContext>,
    label: &str,
) -> Capture {
    let submission = context.submit_frame(pending.frame.finish()).unwrap();
    // 后续read helper只提交独立copy/readback，不编码Renderer或推进temporal。
    let read = |texture: &wgpu::Texture, bytes| {
        super::super::target_budget::support::read(
            texture,
            bytes,
            context.device(),
            context.queue(),
        )
    };
    let rgba = read(&pending.output, 4);
    let hdr = read(&pending.hdr, 8);
    let raw = std::array::from_fn(|i| {
        pending.consumer.copies[i]
            .as_ref()
            .map_or_else(Vec::new, |texture| {
                read(texture, if i == 1 || i == 3 { 8 } else { 4 })
            })
    });
    let capture = Capture {
        rgba,
        hdr,
        raw,
        metadata: pending.consumer.metadata,
        lookup: pending.lookup,
        submission: submission.sequence(),
    };
    save(label, &capture);
    assert!(capture
        .hdr
        .as_chunks::<2>()
        .0
        .iter()
        .all(|p| u16::from_le_bytes(*p) & 0x7c00 != 0x7c00));
    assert!(capture
        .hdr
        .as_chunks::<8>()
        .0
        .iter()
        .any(|p| p[..6].iter().any(|b| *b != 0)));
    capture
}
fn save(label: &str, capture: &Capture) {
    let mut bank = Vec::new();
    let mut directory = Vec::new();
    for (name, bytes) in [
        ("rgba", &capture.rgba),
        ("hdr_rgba16f", &capture.hdr),
        ("depth_r32f", &capture.raw[0]),
        ("normal_rgba16f", &capture.raw[1]),
        ("id_r32u", &capture.raw[2]),
        ("motion_rgba16f", &capture.raw[3]),
    ] {
        directory.push(serde_json::json!({"role":name,"offset":bank.len(),"bytes":bytes.len()}));
        bank.extend_from_slice(bytes);
    }
    let metadata = serde_json::to_vec(&serde_json::json!({"extent":EXTENT,"submission_sequence":capture.submission,
        "bank":directory,"source_objects":capture.lookup.as_ref(),"views":capture.metadata.iter().map(|m| {
            serde_json::json!({"id":m.view_id,"rect":[m.rect.x,m.rect.y,m.rect.width,m.rect.height],
            "projection_extent":m.projection_extent,"frame":m.frame_index,"scene_revision":m.scene_revision,
            "identity_generation":m.identity_generation,"mask":m.requested.bits(),"samples":m.source_sample_count,
            "depth_convention":format!("{:?}",m.depth_convention),"world_origin":m.world_frame.origin()})
        }).collect::<Vec<_>>() })).unwrap();
    // 单个追加原件包含8B magic、u64LE JSON长度、UTF8目录及完整raw bank；失败前写入。
    let mut evidence = b"XORMOT01".to_vec();
    evidence.extend_from_slice(&(metadata.len() as u64).to_le_bytes());
    evidence.extend(metadata);
    evidence.extend(bank);
    super::super::image::save(label, "motion", &evidence);
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn equal_surface(
    actual: &Capture,
    reference: &Capture,
) {
    assert_eq!(actual.rgba, reference.rgba, "motion不能改变实际主图RGBA");
    assert_eq!(actual.hdr, reference.hdr, "motion不能改变实际HDR");
    assert_eq!(
        &actual.raw[..3],
        &reference.raw[..3],
        "nearest属性附件必须保持原位逐字节"
    );
    assert_eq!(actual.lookup, reference.lookup);
}
