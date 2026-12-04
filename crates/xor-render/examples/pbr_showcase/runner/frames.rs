//! 原生产共同提交和有限积累；最后回读仍与实际生产帧使用同一工厂encoder。
use super::super::{capture, world_scene::WorldPlacement};
use serde_json::{json, Value};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuFrameEncoder};
use xor_render::{
    canvas::RenderCanvasRequest,
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasRenderer},
    production::TemporalAaMode,
};

pub(crate) struct ImageFrame {
    pub(crate) pixels: Vec<u8>,
    pub(crate) submissions: Vec<Value>,
}

pub(crate) const fn count(mode: TemporalAaMode) -> u32 {
    match mode {
        TemporalAaMode::Disabled => 1,
        TemporalAaMode::Taa => 8,
    }
}

pub(crate) fn image(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    output: &capture::Output,
    extent: [u32; 2],
    request: &RenderCanvasRequest,
    world: Option<&WorldPlacement>,
    mode: TemporalAaMode,
) -> Result<ImageFrame, String> {
    let mut submissions = Vec::with_capacity(count(mode) as usize);
    let mut pixels = None;
    for sample in 0..count(mode) {
        let mut frame = context.create_frame_encoder(Some("PBR生产相机积累与最终附件回读"));
        encode(renderer, &mut frame, output, extent, request, world)?;
        let readback = (sample + 1 == count(mode))
            .then(|| output.encode_readback(context.device(), frame.encoder_mut()));
        // 各帧依次真正提交，下一帧Prelude才能读取上一实际提交的HDR与姿态。
        let receipt = context
            .submit_frame(frame.finish())
            .map_err(|e| e.to_string())?;
        capture::wait(context.device())?;
        submissions.push(json!({
            "sample":sample,"samples_per_camera":count(mode),
            "cut_revision":request.view_camera.map(|view| view.cut_revision),
            "submit_sequence":receipt.sequence(),
            "frame_index":renderer.diagnostics().frame_index,
            "scope":"真实共同提交回执；宿主随后等待GPU；不代表Surface呈现或FPS",
        }));
        if let Some(readback) = readback {
            pixels = Some(readback.pixels(context.device())?);
        }
    }
    Ok(ImageFrame {
        pixels: pixels.expect("非零有限积累的最后一帧必须回读"),
        submissions,
    })
}

pub(crate) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    frame: &mut GpuFrameEncoder,
    output: &capture::Output,
    [width, height]: [u32; 2],
    request: &RenderCanvasRequest,
    world: Option<&WorldPlacement>,
) -> Result<(), String> {
    let attachments = WgpuCanvasAttachments {
        color_view: output.view(),
        resolve_target: None,
        format: capture::FORMAT,
        width,
        height,
        sample_count: 1,
    };
    if let Some(world) = world {
        let request = world.request(request);
        renderer
            .render_world_frame(frame, attachments, std::slice::from_ref(&request))
            .map_err(|e| e.to_string())
    } else {
        renderer
            .render_frame(frame, attachments, std::slice::from_ref(request))
            .map_err(|e| e.to_string())
    }
}
