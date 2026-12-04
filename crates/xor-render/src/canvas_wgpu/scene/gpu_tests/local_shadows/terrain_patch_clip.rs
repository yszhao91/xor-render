//! 真NoLOD地形与保留全部patch的旧Raster对照；读取Main/Depth/ID/CSM及局部阴影原件。
use super::super::{data_layers::fixture as base, temporal_motion::capture};
use super::*;
use crate::canvas::{CanvasAuxiliaryOutputs, RenderViewCamera};
use crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey;

#[test]
#[ignore = "真实GPU：NoLOD canonical patch门，Storage/Attributes、Main/Depth/ID、CSM及独立off-camera局部影"]
fn terrain_patch_clip_actual_no_lod_main_surface_and_light_depth_match_unculled_reference() {
    for attributes in [false, true] {
        let ctx = base::context(attributes);
        let (mut scene, assets) = crate::canvas_wgpu::scene::mesh::patch_bounds::tests::input();
        scene.camera = Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
            position: [-100., 100., -100.],
            rotation_degrees: [0.; 3],
            target: Some([-100., 0., -100.]),
            up: Some([0., 0., 1.]),
            projection: CanvasProjection::Orthographic {
                vertical_size: 80.,
                near: 0.1,
                far: 300.,
            },
        });
        scene.environment.mode = crate::canvas_scene::EnvironmentMode::Disabled;
        let mut sun = CanvasSceneLight::new("patch-sun", CanvasLightKind::Directional);
        sun.direction = [-0.3, -1., -0.4];
        let mut point = CanvasSceneLight::new("off-camera-patch-light", CanvasLightKind::Point);
        point.position = [100., 20., 100.];
        point.range = 80.;
        point.local_shadow.enabled = true;
        scene.lights = vec![sun, point];
        let requests = vec![RenderCanvasRequest {
            id: "patch-view".into(),
            profile: RenderCanvasProfile::Game,
            rect: PhysicalCanvasRect::new(0, 0, 64, 32),
            clear_color: [0., 0., 0., 1.],
            auxiliary_outputs: CanvasAuxiliaryOutputs {
                depth: true,
                normal_roughness: true,
                object_id: true,
                motion_vectors: false,
            },
            view_camera: Some(RenderViewCamera {
                camera: scene.camera.unwrap(),
                cut_revision: 1,
                visibility_distance: Default::default(),
            }),
        }];
        let mut config = base::config();
        config.gpu_visibility = !attributes;
        config.gpu_mesh_lod = false;
        // 原逐Args与Attributes fallback真实降低提交条数；MDI切段/Count地址由独立CPU合同覆盖。
        config.gpu_multi_draw = false;
        config.shadow_quality = ShadowQuality::Low;
        config.directional_shadow_mode = DirectionalShadowMode::Cascades2;
        config.shadow_cascades.max_distance = 300.;
        config.geometry_page_bytes = 16 << 20;
        let mut actual = base::renderer(&ctx, &scene, &assets, config);
        let mut reference = base::renderer(&ctx, &scene, &assets, config);
        let draw = |r: &mut WgpuCanvasRenderer, label: &str| {
            capture::submit(capture::encode(r, &ctx, &requests).unwrap(), &ctx, label)
        };
        draw(&mut actual, &format!("patch-{attributes}-warm"));
        draw(
            &mut reference,
            &format!("patch-{attributes}-reference-warm"),
        );
        assert!(actual.scene.mesh.lod.sources.is_empty());
        assert_eq!(
            actual
                .scene
                .mesh
                .batches
                .iter()
                .filter(|b| b.terrain_patch_bounds.is_some())
                .count(),
            4
        );
        // 测试对照只关闭新增canonical Raster门，保留同一PSO/资源/Compute/材质/相机。
        for batch in &mut reference.scene.mesh.batches {
            batch.terrain_patch_bounds = None;
        }
        let a = draw(&mut actual, &format!("patch-{attributes}-actual"));
        let b = draw(&mut reference, &format!("patch-{attributes}-unculled"));
        capture::equal_surface(&a, &b);
        assert!(
            a.raw[2]
                .as_chunks::<4>()
                .0
                .iter()
                .any(|v| u32::from_le_bytes(*v) != 0),
            "真实ID附件必须包含地形，不能只比较空图"
        );
        for cascade_index in 0..2 {
            let key = ShadowSliceKey {
                family_slot: 0,
                cascade_index,
            };
            let depth = super::super::cascaded_shadows::observation::depth;
            assert_eq!(
                depth(
                    &actual,
                    &ctx,
                    key,
                    &format!("patch-{attributes}-csm-{cascade_index}-actual"),
                    false
                ),
                depth(
                    &reference,
                    &ctx,
                    key,
                    &format!("patch-{attributes}-csm-{cascade_index}-reference"),
                    false
                )
            );
        }
        let local_a = actual.scene.local_shadows.lighting_snapshot().unwrap();
        let local_b = reference.scene.local_shadows.lighting_snapshot().unwrap();
        let depth_a = super::observation::depth(
            local_a.test_texture(),
            &ctx,
            &format!("patch-{attributes}-local-actual"),
        );
        let depth_b = super::observation::depth(
            local_b.test_texture(),
            &ctx,
            &format!("patch-{attributes}-local-reference"),
        );
        assert_eq!(depth_a, depth_b);
        assert!(
            depth_a.iter().flatten().any(|&d| d < 1.),
            "相机外patch3必须仍在自身灯影中，不可复用主图patch0集"
        );
        let a_work = actual.diagnostics().work;
        let b_work = reference.diagnostics().work;
        if attributes {
            assert!(a_work.submitted_triangles < b_work.submitted_triangles);
        } else {
            assert!(a_work.indirect_indexed_draw_calls < b_work.indirect_indexed_draw_calls);
        }
        super::super::image::save(&format!("patch-{attributes}-work"),"json",&serde_json::to_vec_pretty(&serde_json::json!({
            "adapter":format!("{:?}",ctx.adapter().get_info()),"actual":a_work,"unculled":b_work,
            "scope":"CPU canonical patch Raster gate，原Actor GPU compute未改；非GPU帧时间/成熟质量报告"
        })).unwrap());
    }
}
