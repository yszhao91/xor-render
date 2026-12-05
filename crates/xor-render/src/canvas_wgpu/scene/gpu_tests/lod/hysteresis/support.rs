//! 实际selected/history/Params和source表原件先保存；不把CPU期望写回GPU。
use super::*;

pub(super) struct State {
    pub facts: capture::Facts,
    pub history: Vec<u32>,
    pub params: Vec<u32>,
    pub stride: usize,
}

pub(super) fn scene(vertical_size: f32) -> CanvasSceneSnapshot {
    let mut scene = fixture::scene();
    scene.objects.truncate(1);
    scene.objects[0].position = [0.0; 3];
    scene.objects[0].scale = [1.0; 3];
    scene.camera.as_mut().unwrap().projection = CanvasProjection::Orthographic {
        vertical_size,
        near: 0.1,
        far: 100.0,
    };
    scene
}

pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        mesh_lod_screen_error_pixels: 2.5,
        ..fixture::config()
    }
}

pub(super) fn view(id: &str, x: u32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: id.into(),
        rect: PhysicalCanvasRect::new(x, 0, 31, 65),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }
}

pub(super) fn state(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> State {
    let facts = capture::facts(renderer, device, queue, label);
    let lod = renderer.scene.lod.as_ref().unwrap();
    let (parameters, stride) = lod.test_history_params();
    let read = |buffer: &wgpu::Buffer| {
        super::super::super::visibility::read_buffer(device, queue, buffer, 0, buffer.size())
    };
    let history = read(lod.test_history());
    let params = read(parameters);
    for (name, words) in [("history", &history), ("params", &params)] {
        super::super::super::image::save(
            &format!("{label}-{name}"),
            "u32",
            bytemuck::cast_slice(words),
        );
    }
    let tables = renderer.scene.instance_buffers.storage_buffers().unwrap();
    for (name, table) in [
        ("models", tables[0]),
        ("refs", tables[2]),
        ("meta", tables[3]),
    ] {
        let raw = read(table);
        super::super::super::image::save(
            &format!("{label}-{name}"),
            "u32",
            bytemuck::cast_slice(&raw),
        );
    }
    State {
        facts,
        history,
        params,
        stride: stride as usize / 4,
    }
}

pub(super) fn history_row(state: &State, output: usize) -> &[u32] {
    let slot = state.params[output * state.stride + 52] as usize;
    let first = slot * state.facts.sources.len() * 8;
    &state.history[first..first + 8]
}

pub(super) fn selected(state: &State, view: usize) -> u32 {
    assert_eq!(state.facts.sources, ["near"]);
    state.facts.selected[view]
}

pub(super) fn verify(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    requests: &[RenderCanvasRequest],
    levels: &[u32],
    label: &str,
) -> State {
    renderer.set_scene(scene);
    let actual = capture::draw(renderer, device, queue, requests);
    capture::save(&format!("{label}-actual"), &actual);
    let actual_state = state(renderer, device, queue, label);
    let inputs = serde_json::json!({"scene":scene,"threshold":renderer.scene.config.mesh_lod_screen_error_pixels,
        "views":requests.iter().map(|r|serde_json::json!({"id":r.id,"rect":[r.rect.x,r.rect.y,r.rect.width,r.rect.height],
            "profile":format!("{:?}",r.profile)})).collect::<Vec<_>>(),"expected_levels":levels,
        "orthographic_exact_unit_model_error_pixels":"height * 0.125 / vertical_size"});
    super::super::super::image::save(
        &format!("{label}-inputs"),
        "json",
        serde_json::to_string_pretty(&inputs).unwrap().as_bytes(),
    );
    // 整帧原件和全部view参考先保存，再开始首断言，避免丢第二view的失败参考。
    let mut references = Vec::new();
    for (output, &level) in levels.iter().enumerate() {
        let mut cfg = config();
        cfg.gpu_mesh_lod = false;
        let mut reference = fixture::renderer(
            device,
            &fixture::manual(scene, &[level]),
            &fixture::assets(),
            cfg,
        );
        // Bloom 采样整帧附件，参考必须保留所有原视口，避免少画邻接视口改变边缘颜色。
        // 此夹具各级是相同平面；下面再验证全部手工级别的 HDR 完全一致。
        let expected = capture::draw(&mut reference, device, queue, requests);
        capture::save(
            &format!("{label}-reference-view{output}-before-gates"),
            &expected,
        );
        references.push(expected);
    }
    for reference in &references {
        assert_eq!(
            reference.hdr, references[0].hdr,
            "手工平面级别必须保持整帧 HDR 一致"
        );
    }
    for (output, (&level, request)) in levels.iter().zip(requests).enumerate() {
        oracle::crop_equal(
            &format!("{label}-view{output}"),
            &actual,
            &references[output],
            [
                request.rect.x,
                request.rect.y,
                request.rect.width,
                request.rect.height,
            ],
        );
        assert!(actual_state.facts.active[output]);
        assert_eq!(selected(&actual_state, output), level);
        for (bin_index, bin) in actual_state.facts.bins.iter().enumerate() {
            let count = u32::from(bin[7] == level);
            let args = (output * actual_state.facts.bins.len() * 2 + bin_index) * 5;
            assert_eq!(
                &actual_state.facts.args[args..args + 5],
                &[bin[3], count, bin[2], 0, 0]
            );
            if count == 1 {
                let visible =
                    output * actual_state.facts.candidate_count as usize + bin[0] as usize;
                assert_eq!(actual_state.facts.visible[visible], 0);
            }
        }
    }
    actual_state
}
