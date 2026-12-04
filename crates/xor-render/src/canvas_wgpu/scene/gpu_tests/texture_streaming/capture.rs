//! Renderer仅通过工厂封套提交；回读只提交独立Copy，不推进任何场景历史。
use super::*;
pub(super) struct Pending {
    frame: GpuFrameEncoder,
    output: wgpu::Texture,
    hdr: Option<wgpu::Texture>,
}
pub(super) struct Capture {
    pub rgba: Vec<u8>,
    pub hdr: Vec<u8>,
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let device = context.device();
    let output = super::super::target_budget::support::texture(device, FORMAT, fixture::EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E83 real texture streaming frame"));
    renderer.render_frame(
        &mut frame,
        WgpuCanvasAttachments {
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: fixture::EXTENT[0],
            height: fixture::EXTENT[1],
            sample_count: 1,
        },
        requests,
    )?;
    let hdr = (!requests.is_empty()).then(|| {
        super::super::target_budget::probe::draw(
            device,
            frame.encoder_mut(),
            &renderer.scene.targets.as_ref().unwrap().hdr,
            fixture::EXTENT,
            false,
        )
    });
    Ok(Pending { frame, output, hdr })
}
pub(super) fn submit(pending: Pending, context: &Arc<GpuContext>) -> Capture {
    context.submit_frame(pending.frame.finish()).unwrap();
    Capture {
        rgba: super::super::target_budget::support::read(
            &pending.output,
            4,
            context.device(),
            context.queue(),
        ),
        hdr: pending.hdr.map_or_else(Vec::new, |hdr| {
            super::super::target_budget::support::read(&hdr, 8, context.device(), context.queue())
        }),
    }
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    request: &RenderCanvasRequest,
) -> Capture {
    let pending = encode(renderer, context, std::slice::from_ref(request)).unwrap();
    let stats = renderer.scene.texture_streaming_stats();
    assert!(
        stats.new_padded_copy_bytes + stats.replayed_copy_bytes <= 512,
        "同域实际Copy必须共同计费"
    );
    submit(pending, context)
}
pub(super) fn converge(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    request: &RenderCanvasRequest,
    firsts: [u32; 2],
    label: &str,
) -> Capture {
    let mut facts = Vec::new();
    for index in 0..64 {
        let capture = draw(renderer, context, request);
        facts.push(serde_json::json!({"step":index,"streaming":renderer.scene.texture_streaming_stats(),"work":renderer.diagnostics().work}));
        let cache = renderer.scene.materials.as_ref().unwrap();
        let directory = cache.texture_graph_layout();
        let ready = ["revision-image", "stream-emissive"]
            .into_iter()
            .zip(firsts)
            .all(|(key, first)| {
                directory
                    .iter()
                    .any(|t| t.key == key && t.first_source_mip == first)
            });
        if ready && !renderer.material_texture_residency_status().pending {
            observation::json(&format!("{label}-steps"), serde_json::json!(facts));
            save(label, &capture);
            return capture;
        }
    }
    observation::json(&format!("{label}-steps"), serde_json::json!(facts));
    panic!("有界64次实际帧未完成合法自动驻留目标 {firsts:?}")
}
pub(super) fn save(label: &str, capture: &Capture) {
    super::super::image::save(label, "rgba", &capture.rgba);
    super::super::image::save(label, "rgba16f", &capture.hdr);
}
pub(super) fn equal(label: &str, a: &Capture, b: &Capture) {
    save(&format!("{label}-compare-actual"), a);
    save(&format!("{label}-compare-reference"), b);
    assert!(
        a.rgba == b.rgba && a.hdr == b.hdr,
        "{label}同实际尾/相机的独立固定policy图必须逐字节相等"
    );
    assert!(a
        .hdr
        .as_chunks::<8>()
        .0
        .iter()
        .any(|pixel| pixel[..6].iter().any(|b| *b != 0)));
    assert!(a
        .hdr
        .as_chunks::<2>()
        .0
        .iter()
        .all(|v| half::f16::from_le_bytes(*v).is_finite()));
}
pub(super) fn reference(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    request: &RenderCanvasRequest,
    policy: MaterialTextureResidencyPolicy,
    actual: &Capture,
    label: &str,
) {
    let mut fixed = fixture::renderer(context, scene, assets, fixture::config(policy));
    equal(
        label,
        actual,
        &submit(
            encode(&mut fixed, context, std::slice::from_ref(request)).unwrap(),
            context,
        ),
    );
}
