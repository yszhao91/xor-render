//! 捕获真实公开帧和实际LOD输出Buffer；原件先保存，再由独立oracle断言。
use super::*;

pub(super) const EXTENT: [u32; 2] = [97, 65];
pub(super) struct Facts {
    pub selected: Vec<u32>,
    pub visible: Vec<u32>,
    pub args: Vec<u32>,
    pub sources: Vec<String>,
    pub bins: Vec<[u32; 8]>,
    pub active: [bool; 16],
    pub candidate_count: u32,
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    requests: &[RenderCanvasRequest],
) -> Result<frame::Pending, CanvasRenderError> {
    let mut pending = frame::encode_requests(renderer, device, queue, EXTENT, EXTENT, requests)?;
    if !requests.is_empty() {
        pending.hdr = Some(probe::draw(
            device,
            &mut pending.encoder,
            &renderer.scene.targets.as_ref().unwrap().hdr,
            EXTENT,
            false,
        ));
    }
    Ok(pending)
}

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    requests: &[RenderCanvasRequest],
) -> frame::Capture {
    encode(renderer, device, queue, requests)
        .unwrap()
        .submit(device, queue)
}

pub(super) fn facts(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> Facts {
    let lod = renderer
        .scene
        .lod
        .as_ref()
        .expect("真实LOD资源必须获准且由main消费");
    let outputs = lod.test_outputs();
    let read = |buffer: &wgpu::Buffer| {
        super::super::visibility::read_buffer(device, queue, buffer, 0, buffer.size())
    };
    let (selected, visible, args) = (read(outputs[0]), read(outputs[1]), read(outputs[2]));
    let mut first = 0;
    let mut end = 0;
    let mut previous = None;
    let bins = renderer
        .scene
        .mesh
        .lod
        .bins
        .iter()
        .map(|bin| {
            let owner = (bin.base_batch, bin.level);
            if previous != Some(owner) {
                first = end;
                end = first + bin.sources.end - bin.sources.start;
                previous = Some(owner);
            }
            [
                first,
                end,
                bin.geometry.triangles.start,
                bin.geometry.triangles.end - bin.geometry.triangles.start,
                bin.geometry.edges.start,
                bin.geometry.edges.end - bin.geometry.edges.start,
                bin.sources.start,
                bin.level,
            ]
        })
        .collect();
    let facts = Facts {
        selected,
        visible,
        args,
        bins,
        candidate_count: end,
        sources: renderer
            .scene
            .mesh
            .instance_objects
            .iter()
            .map(|id| id.clone().unwrap())
            .collect(),
        active: renderer.scene.lod_active_views,
    };
    for (kind, words) in [
        ("selected", &facts.selected),
        ("visible", &facts.visible),
        ("args", &facts.args),
    ] {
        super::super::image::save(
            &format!("{label}-{kind}"),
            "u32",
            bytemuck::cast_slice(words),
        );
    }
    let json = serde_json::json!({"sources":facts.sources,"bins":facts.bins,"active_views":facts.active,
        "extent":EXTENT,"candidate_count":facts.candidate_count,"diagnostics":renderer.diagnostics()});
    super::super::image::save(
        label,
        "json",
        serde_json::to_string_pretty(&json).unwrap().as_bytes(),
    );
    facts
}

pub(super) fn save(label: &str, capture: &frame::Capture) {
    super::super::image::save(label, "rgba", &capture.output);
    super::super::image::save(label, "rgba16f", &capture.hdr);
}

pub(super) fn full_equal(label: &str, actual: &frame::Capture, expected: &frame::Capture) {
    save(label, actual);
    save(&format!("{label}-reference"), expected);
    assert!(actual == expected, "{label} Color/HDR实际图像不一致");
}
