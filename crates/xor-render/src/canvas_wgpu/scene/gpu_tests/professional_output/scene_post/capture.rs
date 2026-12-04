//! 只组合原FrameCapture/共同submit，资源及异步读回仍归唯一原Owner。
use super::*;
/// 只保存原已读回原值的有界测试副本，不冒生产Capture Owner或新读回核。
pub(super) struct Readback {
    pub raw: [Vec<u8>; 5],
}
pub(super) struct Pending {
    pub frame: xor_gpu::GpuFrameEncoder,
    pub capture: CanvasFrameCapture,
    pub graph: Value,
}
pub(super) fn plan(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    requests: &[RenderCanvasRequest],
    selected: usize,
) -> CanvasFrameCapture {
    let r = &requests[selected];
    renderer
        .plan_output_capture(
            context,
            CanvasCaptureRequest {
                view_id: r.id.clone(),
                rect: r.rect,
                target_extent: fixture::EXTENT,
                channels: CanvasCaptureChannels::ALL,
            },
        )
        .unwrap()
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    requests: &[RenderCanvasRequest],
    selected: usize,
) -> Result<Pending, CanvasCaptureError> {
    let mut capture = plan(renderer, context, requests, selected);
    let mut frame = context.create_frame_encoder(Some("P2 tracked ScenePost actual frame"));
    renderer.render_output_capture(&mut frame, requests, &mut capture)?;
    let graph=capture.with_output_graph(|g|json!({"passes":g.passes(),"copies":g.layout(),"source_checks":oracle::graph(g,renderer)})).unwrap();
    Ok(Pending {
        frame,
        capture,
        graph,
    })
}
impl Pending {
    pub fn submit(
        self,
        context: &Arc<xor_gpu::GpuContext>,
        p: &project::Project,
        name: &str,
    ) -> Readback {
        let receipt = context.submit_frame(self.frame.finish()).unwrap();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.capture.read_async(move |r| tx.send(r).unwrap());
        super::super::fixture::wait(context, Some(receipt.submission_index().clone()));
        let data = rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
        let raw: [Vec<u8>; 5] =
            std::array::from_fn(|i| data.channel_bytes(oracle::channel(i)).unwrap().to_vec());
        let path = p.root.join(name);
        assert!(!path.exists());
        data.write_to_new_directory(&path).unwrap();
        let mut records = Vec::new();
        for (bytes, label) in raw.iter().zip([
            "sdr.rgba8.bin",
            "hdr.rgba32f.bin",
            "depth.f32.bin",
            "normal.rgba16f.bin",
            "object.u32.bin",
        ]) {
            let file = path.join(label);
            assert!(!file.exists());
            std::fs::write(file, bytes).unwrap();
            records.push(json!({"file":label,"bytes":bytes.len(),"sha256":project::sha(bytes)}));
        }
        p.record(
            &format!("{name}-graph"),
            json!({"graph":self.graph,"raw_channels":records}),
        );
        Readback { raw }
    }
    pub fn cancel(self) {
        drop(self.frame);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.capture.read_async(move |r| {
            tx.send(matches!(r, Err(CanvasCaptureError::NotSubmitted)))
                .unwrap()
        });
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap());
    }
}
pub(super) fn run(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    p: &project::Project,
    name: &str,
    cad: bool,
    selected: usize,
) -> Readback {
    let requests = fixture::requests(renderer, cad);
    encode(renderer, context, &requests, selected)
        .unwrap()
        .submit(context, p, name)
}
