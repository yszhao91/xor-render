//! 有限代表路由：真实刚体、透视/正交相机和裁剪，严格保持原图及所有属性附件。
use super::*;
use xor_gpu::GpuContext;

#[test]
#[ignore = "真实GPU：已提交motion、Direct/Visible/HISM/LOD/Count、1/4×与独立view UV公式"]
fn production_temporal_motion_matches_submitted_pose_and_actual_surface_routes() {
    let context = super::super::shared_surface::fixture::context(false);
    let attributes = fixture::attributes_context();
    for (route, samples, context, mode) in [
        (0, SceneMsaaMode::Disabled, &context, "storage"),
        (1, SceneMsaaMode::Disabled, &context, "storage"),
        (2, SceneMsaaMode::Msaa4x, &context, "storage"),
        (3, SceneMsaaMode::Disabled, &context, "storage"),
        (0, SceneMsaaMode::Disabled, &attributes, "attributes"),
    ] {
        let (scene, assets) = fixture::scene();
        let mut renderer =
            fixture::renderer(context, &scene, &assets, fixture::config(samples, route));
        let mut requests = fixture::requests();
        assert_eq!(
            renderer.scene.pipelines.storage_instances,
            mode == "storage"
        );
        let label = format!("e68-motion-{mode}-r{route}-s{}", samples.sample_count());
        let first = capture::submit(
            capture::encode(&mut renderer, context, &requests).unwrap(),
            context,
            &format!("{label}-first"),
        );
        oracle::validity(&first, false);
        let steady = capture::submit(
            capture::encode(&mut renderer, context, &requests).unwrap(),
            context,
            &format!("{label}-steady"),
        );
        oracle::displacement(&steady, &requests, [0.0; 2]);
        fixture::translate(&mut renderer, [0.125, 0.0625, 0.0]);
        let moved = capture::submit(
            capture::encode(&mut renderer, context, &requests).unwrap(),
            context,
            &format!("{label}-rigid"),
        );
        oracle::displacement(&moved, &requests, [0.125, 0.0625]);
        let reference = fixture::reference(
            context,
            &renderer.scene_snapshot,
            &assets,
            samples,
            &requests,
            &format!("{label}-rigid-reference"),
        );
        capture::equal_surface(&moved, &reference);
        fixture::translate_cameras(&mut requests, [0.125, 0.0625, 0.0]);
        let camera = capture::submit(
            capture::encode(&mut renderer, context, &requests).unwrap(),
            context,
            &format!("{label}-camera"),
        );
        oracle::displacement(&camera, &requests, [-0.125, -0.0625]);
        let reference = fixture::reference(
            context,
            &renderer.scene_snapshot,
            &assets,
            samples,
            &requests,
            &format!("{label}-camera-reference"),
        );
        capture::equal_surface(&camera, &reference);
        routes(&renderer, context, route, &label);
        if route == 3 {
            lod_switch(&mut renderer, context, &mut requests, &label);
        }
    }
    far_plane(&context);
}
fn routes(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, route: u32, label: &str) {
    let diagnostics = renderer.diagnostics();
    let surface = diagnostics
        .cpu_pass_timings
        .iter()
        .find(|p| p.pass == ProductionPass::ScreenSurface)
        .unwrap();
    if route > 0 {
        assert!(surface.work.indirect_indexed_draw_calls > 0);
    }
    if route == 2 {
        assert!(diagnostics.capabilities.gpu_spatial_visibility);
        assert!(
            diagnostics
                .visibility_buffer_memory
                .hierarchy_capacity_bytes
                > 0
        );
    }
    if route == 3 {
        assert!(renderer.scene.lod_active_views[..2].iter().all(|v| *v));
        assert!(diagnostics.mesh_lod_buffer_memory.selected_capacity_bytes > 0);
    }
    if route >= 2
        && context
            .indexed_indirect_count_support()
            .max_count()
            .is_some()
    {
        assert!(surface.work.multi_draw_indexed_indirect_count_calls > 0);
    }
    json(
        &format!("{label}-routes"),
        serde_json::json!({"diagnostics":diagnostics,
        "actual_count_support":format!("{:?}",context.indexed_indirect_count_support()),
        "scope":"真实API与目录费用，不是native命令数/FPS"}),
    );
}
fn selected(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>) -> Vec<u32> {
    let (buffer, _, _) = renderer.scene.lod.as_ref().unwrap().temporal_selected();
    super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        buffer,
        0,
        buffer.size(),
    )
}
fn lod_switch(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &mut [RenderCanvasRequest],
    label: &str,
) {
    let before = selected(renderer, context);
    // 前面已选base；仅透视view逼近真正coarse的后平面，保持朝-Z且不改XY。
    let view = requests[1].view_camera.as_mut().unwrap();
    view.camera.position[2] = -0.875;
    view.camera.target.as_mut().unwrap()[2] = -2.0;
    let changed = capture::submit(
        capture::encode(renderer, context, requests).unwrap(),
        context,
        &format!("{label}-lod-switch"),
    );
    let after = selected(renderer, context);
    super::super::image::save(
        &format!("{label}-lod-selected-before"),
        "u32",
        bytemuck::cast_slice(&before),
    );
    super::super::image::save(
        &format!("{label}-lod-selected-after"),
        "u32",
        bytemuck::cast_slice(&after),
    );
    assert_ne!(before, after, "必须实际切换LOD，而非仅相机变动");
    assert!(before
        .iter()
        .zip(&after)
        .any(|(&old, &new)| old == 1 && new == 0));
    let rect = changed
        .metadata
        .iter()
        .find(|m| m.view_id == requests[1].id)
        .unwrap()
        .rect;
    let mut back = 0;
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            let i = (y * EXTENT[0] + x) as usize;
            if changed.id(i) != 0 && changed.lookup[changed.id(i) as usize] == "back-original" {
                assert_eq!(changed.motion(i), [0.0, 0.0, 0.0, 1.0]);
                back += 1;
            }
        }
    }
    assert!(back > 64);
}
fn far_plane(context: &Arc<GpuContext>) {
    let (scene, assets) = fixture::scene();
    let mut renderer = fixture::renderer(
        context,
        &scene,
        &assets,
        fixture::config(SceneMsaaMode::Msaa4x, 0),
    );
    let mut requests = fixture::requests();
    requests.truncate(1);
    requests[0].auxiliary_outputs = CanvasAuxiliaryOutputs {
        motion_vectors: true,
        ..Default::default()
    };
    let view = requests[0].view_camera.as_mut().unwrap();
    view.camera.position[2] = 1.0;
    view.camera.projection = CanvasProjection::Orthographic {
        vertical_size: 2.8,
        near: 0.5,
        far: 1.0,
    };
    for (round, valid) in [("first", 0.0), ("steady", 1.0)] {
        let frame = capture::submit(
            capture::encode(&mut renderer, context, &requests).unwrap(),
            context,
            &format!("e68-motion-far-{round}"),
        );
        assert!(
            frame.raw[..3].iter().all(Vec::is_empty),
            "motion-only不能偷分配其他解析附件"
        );
        assert_eq!(
            frame.motion((EXTENT[1] / 2 * EXTENT[0] + EXTENT[0] / 2 * 3 / 4) as usize),
            [0.0, 0.0, valid, 1.0]
        );
        assert_eq!(
            frame.motion((EXTENT[1] / 2 * EXTENT[0] + EXTENT[0] / 2 / 4) as usize),
            [0.0; 4]
        );
    }
}
