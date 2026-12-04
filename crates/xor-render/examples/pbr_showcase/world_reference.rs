//! 同一f64作者源的真实近原点对照；候选图已保存后才运行，不作为性能样本。
use super::{
    capture,
    runner::{self, ShowcaseView},
    world_scene::WorldPlacement,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Arc};
use xor_gpu::GpuContext;
use xor_render::{canvas_wgpu::WgpuCanvasRenderer, production::TemporalAaMode};

pub(super) fn run(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    output: &capture::Output,
    world: &WorldPlacement,
    views: &[ShowcaseView],
    rendering: ([u32; 2], TemporalAaMode),
    directory: &Path,
) -> Result<Value, String> {
    let (extent, mode) = rendering;
    // 参考绝不沿用原f32模型位移；它只消费候选真正使用的同一f64源局部化结果。
    let scene = world
        .frame()
        .localize(world.source())
        .map_err(|e| e.to_string())?;
    let world_requests = views
        .iter()
        .enumerate()
        .map(|(index, view)| {
            let revision = u64::try_from(index).map_err(|e| e.to_string())? + 1;
            Ok(world.request(&runner::request(view, extent, revision)))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let requests = world
        .frame()
        .localize_requests(&world_requests)
        .map_err(|e| e.to_string())?;
    renderer.set_scene(&scene);
    let mut comparisons = Vec::with_capacity(views.len());
    let mut equal = true;
    for (view, request) in views.iter().zip(&requests) {
        let candidate_path = directory.join(format!("{}.rgba", view.label));
        let candidate = std::fs::read(&candidate_path).map_err(|e| e.to_string())?;
        // TAA候选固定8*N帧；同renderer此处起始Halton相位mod8一致。
        // 切回局部源后同cut首帧无历史，再连续8次真正提交，不能借旧图蒙混strict对照。
        let image = runner::frames::image(renderer, context, output, extent, request, None, mode)?;
        let pixels = image.pixels;
        if !runner::hdr_ready(renderer) {
            return Err("同源参考未保持真实HDR ready，拒绝发布预览替代图".into());
        }
        if candidate.len() != pixels.len() || !candidate.len().is_multiple_of(4) {
            return Err("同源参考RGBA长度必须与已保存候选的紧凑RGBA严格一致".into());
        }
        let changed_pixels = candidate
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pixels.as_chunks::<4>().0.iter())
            .filter(|(candidate, reference)| candidate != reference)
            .count();
        let maximum_component_delta = candidate
            .iter()
            .zip(&pixels)
            .map(|(candidate, reference)| candidate.abs_diff(*reference))
            .max()
            .unwrap_or(0);
        let matched = candidate == pixels;
        equal &= matched;
        let mut comparison = json!({
            "candidate_label":view.label,"candidate_rgba_path":candidate_path,
            "candidate_rgba_sha256":format!("{:x}", Sha256::digest(&candidate)),
            "equal":matched,"changed_pixels":changed_pixels,
            "maximum_component_delta":maximum_component_delta,
        });
        let facts = json!({
            "entry":"set_scene / render_frame / submit_frame", "validation_only":true,
            "source":"frame.localize(authoritative f64 source)",
            "source_world_frame":world.summary(), "camera":request.view_camera,
            "reference_frame_index":renderer.diagnostics().frame_index,
            "image_submissions":image.submissions,
            "diagnostics":renderer.diagnostics(), "strict_comparison":comparison,
            "scope":"原候选全部保存后的同源局部GPU参考；逐字节相等，无像素容差；全部额外工作只用于正确性验证",
        });
        comparison["reference"] = capture::save(
            directory,
            &format!("{}-local-reference", view.label),
            extent,
            &pixels,
            &facts,
        )?;
        comparisons.push(comparison);
    }
    // 不让验证过程将宿主示例留在局部模式；恢复同一源，renderer随后由宿主正常释放。
    renderer
        .set_world_scene(world.source(), world.frame())
        .map_err(|e| e.to_string())?;
    Ok(json!({
        "equal":equal,"comparison":"byte_exact_rgba8", "validation_only":true,
        "scope":"同一现renderer/context/output；所有候选图与诊断先保存；参考工作不计入原候选诊断或性能",
        "views":comparisons,"image_frames_per_camera":runner::frames::count(mode),
    }))
}
