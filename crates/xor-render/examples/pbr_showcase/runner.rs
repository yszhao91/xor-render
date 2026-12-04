//! 同一个公开生产Canvas渲染器完成HDR准备和多相机离屏出图。
use super::{capture, device, validation, world_reference, world_scene::WorldPlacement};
use serde_json::{json, Value};
use std::path::PathBuf;
use xor_render::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasDisplayStyle, CanvasSceneCamera, CanvasSceneSnapshot, EnvironmentMode},
    canvas_wgpu::WgpuCanvasRenderer,
    canvas_world::CanvasWorldFrame,
    production::{ProductionRendererConfig, RenderAssetSnapshot},
};

#[path = "runner/frames.rs"]
pub(super) mod frames;

pub(super) struct ShowcaseView {
    pub label: String,
    pub camera: CanvasSceneCamera,
}

pub(super) struct ShowcaseInput {
    pub scene: CanvasSceneSnapshot,
    pub assets: RenderAssetSnapshot,
    pub config: ProductionRendererConfig,
    pub extent: [u32; 2],
    pub backend: wgpu::Backends,
    pub output_dir: PathBuf,
    pub views: Vec<ShowcaseView>,
    pub world_frame: Option<CanvasWorldFrame>,
}

pub(super) fn run(input: ShowcaseInput) -> Result<Value, String> {
    validation::validate_input(&input)?;
    // 全部源与相机的世界转换在设备创建之前完成；默认不构造另一份场景。
    let world = input
        .world_frame
        .map(|frame| WorldPlacement::new(frame, &input.scene, &input.views))
        .transpose()?;
    let context = device::acquire(input.backend)?;
    let device = context.device();
    let mut renderer =
        WgpuCanvasRenderer::try_with_context(&context, capture::FORMAT, 1, input.config)
            .map_err(|e| e.to_string())?;
    let output = capture::Output::new(device, input.extent)?;
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.replace_assets(input.assets);
    if let Some(world) = &world {
        renderer
            .set_world_scene(world.source(), world.frame())
            .map_err(|error| error.to_string())?;
    } else {
        renderer.replace_scene(input.scene);
    }
    std::fs::create_dir_all(&input.output_dir).map_err(|e| e.to_string())?;

    // 原HDR及按需Sheen派生都须真实完成；最多64帧，失败不发布GGX替代图。
    let warm_request = request(&input.views[0], input.extent, 0);
    let mut warm_frames = Vec::new();
    for _ in 0..64 {
        let mut frame = context.create_frame_encoder(Some("PBR展示有界HDR准备帧"));
        frames::encode(
            &mut renderer,
            &mut frame,
            &output,
            input.extent,
            &warm_request,
            world.as_ref(),
        )?;
        let receipt = context
            .submit_frame(frame.finish())
            .map_err(|e| e.to_string())?;
        capture::wait(device)?;
        let facts = renderer.diagnostics();
        warm_frames.push(json!({"submit_sequence":receipt.sequence(),"diagnostics":facts}));
        if hdr_ready(&renderer) {
            break;
        }
    }
    if !hdr_ready(&renderer) {
        return Err(format!(
            "64次真实提交后HDR或Sheen派生仍未就绪：{:?}",
            renderer.diagnostics().environment
        ));
    }
    let mut images = Vec::with_capacity(input.views.len());
    for (index, camera) in input.views.iter().enumerate() {
        let revision = u64::try_from(index).map_err(|e| e.to_string())? + 1;
        let request = request(camera, input.extent, revision);
        let image = frames::image(
            &mut renderer,
            &context,
            &output,
            input.extent,
            &request,
            world.as_ref(),
            input.config.temporal_aa,
        )?;
        let pixels = image.pixels;
        if !hdr_ready(&renderer) {
            return Err("实际出图帧失去HDR ready，不发布预览替代图".into());
        }
        let mut facts = json!({
            "camera":camera.camera,"cut_revision":revision,
            "image_submissions":image.submissions,
            "profile":"Game","config_debug":format!("{:?}", input.config),
            "environment_input":renderer.scene_snapshot().environment,
            "diagnostics":renderer.diagnostics(),
            "scope":"真实生产Renderer最终sRGB附件；没有私有材质Shader或HDR探针；观察不是FPS验收",
        });
        if let Some(world) = &world {
            facts["world_coordinates"] = world.report(&request);
        }
        images.push(capture::save(
            &input.output_dir,
            &camera.label,
            input.extent,
            &pixels,
            &facts,
        )?);
    }
    // 所有候选图与诊断先封存，再编码参考；额外重建/回读不进入候选性能样本。
    let same_source_reference = world
        .as_ref()
        .map(|world| {
            world_reference::run(
                &mut renderer,
                &context,
                &output,
                world,
                &input.views,
                (input.extent, input.config.temporal_aa),
                &input.output_dir,
            )
        })
        .transpose()?;
    let mut report = json!({
        "schema":"XOR_PBR_SHOWCASE_V1","status":"rendered",
        "adapter":format!("{:?}", context.adapter().get_info()),
        "actual_features":format!("{:?}", device.features()),
        "actual_limits":format!("{:?}", device.limits()),
        "output_format":format!("{:?}", capture::FORMAT),
        "extent":input.extent,"output_sample_count":1,
        "config_debug":format!("{:?}", input.config),
        "warm_frames":warm_frames,"images":images,
        "image_frames_per_camera":frames::count(input.config.temporal_aa),
        "submission_entry":"GpuContext::create_frame_encoder / render_frame or render_world_frame / submit_frame",
        "hdr_exported":false,
        "scope":"实际外部PBR模型视觉观察；GPU timing仅为原生产诊断中带frame_id的样本，不推导FPS或大场景收益",
    });
    if let Some(world) = &world {
        report["world_coordinates"] = world.summary();
    }
    if let Some(reference) = same_source_reference {
        if reference["equal"] != true {
            report["status"] = json!("failed_same_source_reference");
        }
        report["world_same_source_reference"] = reference;
    }
    Ok(report)
}

pub(super) fn request(
    view: &ShowcaseView,
    [width, height]: [u32; 2],
    cut_revision: u64,
) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "pbr-showcase".into(),
        rect: PhysicalCanvasRect::new(0, 0, width, height),
        profile: RenderCanvasProfile::Game,
        view_camera: Some(RenderViewCamera {
            visibility_distance: Default::default(),
            camera: view.camera,
            cut_revision,
        }),
        clear_color: [0.025, 0.025, 0.025, 1.0],
    }
}

pub(super) fn hdr_ready(renderer: &WgpuCanvasRenderer) -> bool {
    let environment = &renderer.diagnostics().environment;
    environment.recorded
        && environment.ready
        && environment.supported_cook
        && environment.supported_sampling
        && environment.actual_mode == EnvironmentMode::HdrIbl
        && (!environment.sheen_requested
            || (environment.sheen_energy_ready && environment.sheen_environment_ready))
        && environment
            .source_size
            .iter()
            .all(|dimension| *dimension > 0)
}
