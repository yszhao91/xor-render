//! 真实同帧Mask深度决定遮挡：不可编辑前景阻挡，透明孔洞仍可选择后景。
use super::*;

#[test]
#[ignore = "真实GPU：不可编辑最近Surface不得回退CPU穿透，Mask孔洞保持原选择"]
fn production_object_pick_queue_readonly_surface_blocks_cpu_candidate_behind_it() {
    let context = shared_surface::fixture::context(false);
    let (mut scene, assets) = shared_surface::fixture::scene_assets();
    scene.objects.retain(|object| object.id != "blend-excluded");
    for object in &mut scene.objects {
        object.selectable = object.id != "front-original";
        // 原实际mesh三角作为CPU选择数据，避免借内置Plane占位证明后景命中。
        let mesh = assets
            .meshes
            .iter()
            .find(|mesh| Some(mesh.key.as_str()) == object.mesh_asset.as_deref())
            .unwrap();
        object.pick_triangles = Arc::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|indices| std::array::from_fn(|i| mesh.vertices[indices[i] as usize].position))
                .collect(),
        );
    }
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Disabled,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        default_directional_light_when_empty: false,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let mut requests = shared_surface::fixture::requests(CanvasAuxiliaryOutputs::NONE);
    requests.truncate(1);
    requests[0].profile = RenderCanvasProfile::Scene3D;
    requests[0].view_camera = Some(RenderViewCamera {
        camera: scene.camera.unwrap(),
        cut_revision: 1,
        visibility_distance: Default::default(),
    });
    let mut queue = CanvasObjectPickQueue::default();
    assert!(draw(&context, &mut renderer, &mut queue, &mut requests).is_none());
    queue.configure(&context, &renderer, &config, [96, 48]);
    let mut observations = Vec::new();
    for (x, blocked) in [(0.75, true), (0.25, false)] {
        let inputs =
            [CanvasPointerPhase::Down, CanvasPointerPhase::Up].map(|phase| CanvasPointerInput {
                phase,
                button: Some(CanvasPointerButton::Left),
                normalized_x: x,
                normalized_y: 0.5,
                delta_x: 0.0,
                delta_y: 0.0,
                modifiers: Default::default(),
            });
        let mut cpu = renderer
            .handle_view_pointer_inputs(&mut requests[0], &inputs)
            .unwrap();
        assert_eq!(cpu.picked_object_id.as_deref(), Some("back-original"));
        assert!(cpu.selection_requested, "原CPU可选过滤确实生成后方候选");
        queue.defer_selection(&renderer, &requests[0], &inputs, &mut cpu);
        assert!(!cpu.selection_requested && queue.is_pending());
        let hit = (0..64)
            .find_map(|_| draw(&context, &mut renderer, &mut queue, &mut requests))
            .expect("真实GPU整数ID映射必须有界完成");
        assert_eq!(hit.route, CanvasObjectPickRoute::Gpu);
        observations.push(serde_json::json!({
            "x": x, "route": format!("{:?}", hit.route),
            "id": hit.outcome.picked_object_id,
            "selection_requested": hit.outcome.selection_requested,
            "blocked": hit.outcome.pointer_surface_blocked_reason,
        }));
        crate::canvas_wgpu::merge_object_pick_selection(&mut cpu, hit.outcome);
        assert_eq!(cpu.pointer_surface_blocked_reason.is_some(), blocked);
        assert_eq!(cpu.selection_requested, !blocked);
        if blocked {
            assert!(cpu.picked_object_id.is_none() && cpu.picked_object_ids.is_empty());
            assert!(cpu.double_clicked_object_id.is_none());
            assert!(cpu.picked_world_position.is_none());
        } else {
            assert_eq!(cpu.picked_object_id.as_deref(), Some("back-original"));
        }
    }
    save(
        "r03-object-pick-readonly-foreground",
        &serde_json::json!(observations),
    );
}
