//! 世界源夹具和原生产附件回读；坐标使用二进制精确局部值，参考图不调用localize。
use super::*;

pub(super) fn world(local: &CanvasSceneSnapshot, origin: [f64; 3]) -> CanvasWorldSceneSnapshot {
    let at = |point: [f32; 3]| std::array::from_fn(|axis| origin[axis] + f64::from(point[axis]));
    CanvasWorldSceneSnapshot {
        objects: local
            .objects
            .iter()
            .map(|o| {
                o.clone().with_coordinates(
                    at(o.position),
                    o.pick_path.iter().copied().map(at).collect(),
                )
            })
            .collect(),
        camera: local
            .camera
            .map(|c| c.with_coordinates(at(c.position), c.target.map(at))),
        environment: local.environment.clone(),
        ..Default::default()
    }
}

pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer
}

pub(super) fn capture(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) -> Vec<u8> {
    let request = fixture::request(
        "world-cpu",
        PhysicalCanvasRect::new(0, 0, 64, 32),
        RenderCanvasProfile::Game,
    );
    let actual = fixture::encode(renderer, context, [64, 32], &[request], 1, true, false)
        .unwrap()
        .submit(context);
    // Game 背景为黑，白色 unlit 三角必须真的覆盖像素。
    assert!(
        actual
            .output
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 128 && p[1] > 128 && p[2] > 128)
            .count()
            > 50
    );
    super::super::image::save(label, "rgba", &actual.output);
    actual.output
}

pub(super) fn pointer(
    phase: CanvasPointerPhase,
    button: CanvasPointerButton,
    x: f32,
) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(button),
        normalized_x: x,
        normalized_y: 0.5,
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    }
}

/// 失败不得改变宿主已可绘版本，包括坐标、交互、dirty 和 GPU 目标。
pub(super) fn assert_unchanged(renderer: &WgpuCanvasRenderer, before: &State) {
    assert_eq!(renderer.scene_snapshot(), &before.scene);
    assert_eq!(renderer.asset_snapshot, before.assets);
    assert_eq!(renderer.world_frame(), before.frame);
    assert_eq!(renderer.camera_state(), before.camera);
    assert_eq!(renderer.scene_revision(), before.revision);
    assert_eq!(renderer.scene_dirty, before.dirty);
    assert_eq!(renderer.assets_dirty, before.assets_dirty);
    assert_eq!(renderer.interaction_mode, before.mode);
    assert_eq!(renderer.scene.targets.as_ref().unwrap().hdr, before.hdr);
}

pub(super) struct State {
    scene: CanvasSceneSnapshot,
    assets: RenderAssetSnapshot,
    frame: CanvasWorldFrame,
    camera: crate::canvas_scene::CanvasSceneCamera,
    revision: u64,
    dirty: bool,
    assets_dirty: bool,
    mode: CanvasInteractionMode,
    hdr: wgpu::TextureView,
}
impl State {
    pub(super) fn capture(renderer: &WgpuCanvasRenderer) -> Self {
        Self {
            scene: renderer.scene_snapshot().clone(),
            assets: renderer.asset_snapshot.clone(),
            frame: renderer.world_frame(),
            camera: renderer.camera_state(),
            revision: renderer.scene_revision(),
            dirty: renderer.scene_dirty,
            assets_dirty: renderer.assets_dirty,
            mode: renderer.interaction_mode,
            hdr: renderer.scene.targets.as_ref().unwrap().hdr.clone(),
        }
    }
}
