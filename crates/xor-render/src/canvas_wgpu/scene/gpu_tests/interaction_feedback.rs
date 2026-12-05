//! 真实同帧HDR/AOV，不允许用空view或空ID附件比较伪造不变。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasInteractionRole};
use crate::production::SceneMsaaMode;
mod main_depth;
fn capture(
    renderer: &mut WgpuCanvasRenderer,
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    requests: &[RenderCanvasRequest],
    name: &str,
) -> shared_surface::CapturedFrame {
    shared_surface::submit(
        shared_surface::encode(renderer, context, shared_surface::EXTENT, requests).unwrap(),
        context,
        name,
    )
}
fn assert_outputs(a: &shared_surface::CapturedFrame, b: &shared_surface::CapturedFrame) {
    assert_eq!(a.1.len(), 2);
    assert_eq!(b.1.len(), 2);
    assert_eq!(a.2.len(), 4);
    assert_eq!(b.2.len(), 4);
    for ((ma, da, na, ia), (mb, db, nb, ib)) in a.1.iter().zip(&b.1) {
        assert_eq!(ma.view_id, mb.view_id);
        assert_eq!(da.len(), 96 * 48);
        assert_eq!(db.len(), 96 * 48);
        assert_eq!(na.len(), 96 * 48);
        assert_eq!(nb.len(), 96 * 48);
        assert_eq!(ia.len(), 96 * 48);
        assert_eq!(ib.len(), 96 * 48);
        assert!(da.iter().all(|v| v.is_finite()));
        assert!(db.iter().all(|v| v.is_finite()));
        assert!(na.iter().flatten().all(|v| v.is_finite()));
        assert!(nb.iter().flatten().all(|v| v.is_finite()));
        assert!(ia.iter().any(|id| *id != 0));
        assert!(ib.iter().any(|id| *id != 0));
        assert_eq!(
            da.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            db.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(
            na.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>(),
            nb.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(ia, ib);
    }
    for hit in &b.2 {
        assert!(matches!(
            hit.object_id.as_deref(),
            Some("author" | "occluder")
        ));
    }
}
#[test]
#[ignore = "真实GPU：原生反馈HDR颜色/主深度/AOV身份隔离，Storage/Attributes与遮挡"]
fn direct_native_feedback_changes_only_visible_editor_color_and_preserves_real_surface_outputs() {
    for attributes in [false, true] {
        let context = shared_surface::fixture::context(attributes);
        let mut assets = shared_surface::fixture::scene_assets().1;
        assets.meshes.truncate(1);
        assets.meshes[0].submeshes[0].edge_indices = Some(vec![0, 1, 1, 2, 2, 3, 3, 0].into());
        let mesh = assets.meshes[0].key.clone();
        let camera = shared_surface::fixture::scene_assets().0.camera;
        let mut author = CanvasSceneObject::new("author", CanvasSceneShape::Plane);
        author.mesh_asset = Some(mesh);
        author.material.inline_surface.unlit = true;
        author.material.inline_surface.base_color = [0.4, 0.4, 0.4, 1.];
        author.cast_shadows = false;
        let mut occluder = author.clone();
        occluder.id = "occluder".into();
        occluder.position = [0.5, 0., 1.];
        occluder.scale = [0.5, 1., 1.];
        let mut scene = CanvasSceneSnapshot {
            objects: vec![author.clone(), occluder],
            camera,
            ..Default::default()
        };
        let mut renderer = shared_surface::fixture::renderer(&context, SceneMsaaMode::Disabled, 0);
        renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
        renderer.set_interaction_highlights(false);
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        let requests = shared_surface::fixture::requests(shared_surface::ALL);
        let baseline = capture(
            &mut renderer,
            &context,
            &requests,
            "native-feedback-baseline",
        );
        let depth = main_depth::read(&renderer, &context);
        let mut feedback = author;
        feedback.id = "topology/author/face/native@visual:direct-feedback".into();
        feedback.interaction_role = CanvasInteractionRole::VisualFeedback;
        feedback.selectable = false;
        feedback.hovered = true;
        // 故意保cast=true，GPU角色装配仍不能把纯反馈作为caster/HZB Surface。
        feedback.cast_shadows = true;
        scene.objects.push(feedback.clone());
        renderer.set_scene(&scene);
        let hovered = capture(&mut renderer, &context, &requests, "native-feedback-hover");
        assert_outputs(&baseline, &hovered);
        assert_eq!(
            main_depth::read(&renderer, &context),
            depth,
            "真实Main深度不能被反馈改写"
        );
        assert!(renderer.scene.pipelines.feedback_face.is_some());
        assert!(renderer
            .scene
            .mesh
            .batches
            .iter()
            .filter(|b| b.draw_domain == super::super::mesh::SceneDrawDomain::VisualFeedback)
            .all(|b| !b.casts_shadow));
        let changes = baseline
            .0
            .as_chunks::<4>()
            .0
            .iter()
            .zip(hovered.0.as_chunks::<4>().0.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert!(changes.len() > 20, "面域反馈须有真实可见覆盖");
        assert!(changes.iter().all(|i| i % 96 >= 48), "Game不能出现编辑反馈");
        // 右半有更近的真实面，反馈不能穿透；左半应可见。
        for y in 12..36 {
            for x in 74..86 {
                let i = (y * 96 + x) * 4;
                assert_eq!(&baseline.0[i..i + 4], &hovered.0[i..i + 4]);
            }
        }
        interaction_frames::apply(
            &mut renderer,
            vec![crate::canvas_scene::CanvasInstanceUpdate {
                object_id: feedback.id.clone(),
                selected: Some(true),
                hovered: Some(false),
                ..Default::default()
            }],
        );
        let selected = capture(
            &mut renderer,
            &context,
            &requests,
            "native-feedback-selected",
        );
        assert_outputs(&baseline, &selected);
        assert_ne!(hovered.0, selected.0);
        assert_eq!(main_depth::read(&renderer, &context), depth);
        let idle = capture(
            &mut renderer,
            &context,
            &requests,
            "native-feedback-selected-idle",
        );
        assert_eq!(selected.0, idle.0);
        assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
        scene.objects.pop();
        renderer.set_scene(&scene);
        let cleared = capture(&mut renderer, &context, &requests, "native-feedback-clear");
        assert_eq!(baseline.0, cleared.0);
        assert_outputs(&baseline, &cleared);
        assets
            .meshes
            .push(super::super::mesh::test_native_line_asset());
        feedback.id = "topology/author/edge/native@visual:direct-feedback".into();
        feedback.mesh_asset = Some("native".into());
        feedback.hovered = false;
        feedback.selected = true;
        scene.objects.push(feedback);
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        let edge = capture(&mut renderer, &context, &requests, "native-feedback-edge");
        assert_outputs(&baseline, &edge);
        assert_eq!(main_depth::read(&renderer, &context), depth);
        assert!(
            baseline
                .0
                .as_chunks::<4>()
                .0
                .iter()
                .zip(edge.0.as_chunks::<4>().0.iter())
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .count()
                > 8
        );
        for (i, (a, b)) in baseline
            .0
            .as_chunks::<4>()
            .0
            .iter()
            .zip(edge.0.as_chunks::<4>().0.iter())
            .enumerate()
        {
            if i % 96 < 48 {
                assert_eq!(a, b, "Game不得显示Native边反馈");
            }
        }
    }
}
