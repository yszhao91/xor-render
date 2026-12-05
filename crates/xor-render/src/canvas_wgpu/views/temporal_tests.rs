//! 中央解析的语义/光栅分离；CPU数学合同不冒充GPU图像或提交history验收。
use super::*;
use crate::{
    canvas::{
        CanvasAuxiliaryOutputs, PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest,
        RenderViewCamera,
    },
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::camera::OrbitCamera,
    production::TemporalAaMode,
};
use rcmg_core::Mat4;
use rcmg_game::Vec4;

fn source(projection: CanvasProjection) -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [0., 0., 5.],
        rotation_degrees: [0.; 3],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        projection,
        cull_mask: CanvasLayerMask::from_bits(1 << 31),
    }
}
fn request(
    id: &str,
    profile: RenderCanvasProfile,
    camera: CanvasSceneCamera,
    rect: PhysicalCanvasRect,
) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: id.into(),
        profile,
        rect,
        clear_color: [0.; 4],
        auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
        view_camera: Some(RenderViewCamera {
            camera,
            cut_revision: 3,
            visibility_distance: Default::default(),
        }),
    }
}
fn bits(matrix: Mat4) -> [[u32; 4]; 4] {
    [matrix.x_axis, matrix.y_axis, matrix.z_axis, matrix.w_axis]
        .map(|v| v.to_array().map(f32::to_bits))
}
fn depth(matrix: Mat4, world: Vec4) -> f32 {
    let clip = matrix * world;
    clip.z / clip.w
}

#[test]
fn temporal_raster_eight_phases_keep_semantic_crop_reverse_depth_and_full_cull_envelope() {
    let orbit = OrbitCamera::default();
    for projection in [
        CanvasProjection::Perspective {
            vertical_fov_degrees: 60.,
            near: 0.1,
            far: 10.,
        },
        CanvasProjection::Orthographic {
            vertical_size: 3.,
            near: 0.1,
            far: 10.,
        },
    ] {
        let request = request(
            "clipped",
            RenderCanvasProfile::Game,
            source(projection),
            PhysicalCanvasRect::new(20, 10, 120, 100),
        );
        let reference =
            FrameViewsPlan::plan(std::slice::from_ref(&request), [100, 80], &orbit, 7).unwrap();
        let semantic = reference.views()[0];
        assert_eq!(semantic.rect, PhysicalCanvasRect::new(20, 10, 80, 70));
        assert_eq!(semantic.camera.projection_extent(), [120, 100]);
        let mut phases = Vec::new();
        for ordinal in 0..8 {
            let plan = FrameViewsPlan::plan_for_renderer(
                std::slice::from_ref(&request),
                [100, 80],
                &orbit,
                7,
                TemporalAaMode::Taa,
                ordinal,
            )
            .unwrap();
            let view = plan.views()[0];
            assert_eq!(
                bits(view.camera.projection()),
                bits(semantic.camera.projection())
            );
            assert_eq!(
                bits(view.camera.view_projection()),
                bits(semantic.camera.view_projection())
            );
            assert_eq!(
                view.camera.scene_camera(),
                request.view_camera.unwrap().camera
            );
            assert_eq!(
                view.requested_auxiliary_outputs,
                CanvasAuxiliaryOutputs::NONE
            );
            assert!(
                view.auxiliary_outputs.depth
                    && view.auxiliary_outputs.object_id
                    && view.auxiliary_outputs.motion_vectors
            );
            assert!(!view.auxiliary_outputs.normal_roughness);
            let jitter = view.raster_jitter_pixels();
            assert!(jitter.iter().all(|v| v.is_finite() && v.abs() <= 0.5));
            assert!(!phases.contains(&jitter.map(f32::to_bits)));
            phases.push(jitter.map(f32::to_bits));
            for point in [[0., 0., 0.], [0.3, 0.2, 1.]] {
                let original = view.camera.project_world(point).unwrap();
                let raster = view.raster_camera().project_world(point).unwrap();
                for (((a, b), pixels), shift) in original
                    .into_iter()
                    .zip(raster)
                    .zip([view.rect.width, view.rect.height])
                    .zip(jitter)
                {
                    assert!(((b - a) * pixels as f32 - shift).abs() < 2e-5);
                }
            }
            for (world_z, expected) in [(4.9, 1.), (-5., 0.)] {
                let world = Vec4::new(0., 0., world_z, 1.);
                assert!(
                    (depth(view.raster_camera().view_projection(), world) - expected).abs() < 3e-6
                );
                assert_eq!(
                    depth(view.cull_view_projection(), world).to_bits(),
                    depth(view.camera.view_projection(), world).to_bits()
                );
            }
            // 任一实际抖动光栅边界在共同Flat/HISM包络内；不是只验中央点。
            for [x, y] in [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]] {
                let homogeneous =
                    view.raster_camera().inverse_view_projection() * Vec4::new(x, y, 0.4, 1.);
                let world = homogeneous / homogeneous.w;
                let clip = view.cull_view_projection() * world;
                assert!(clip.x.abs() <= clip.w + 2e-6 && clip.y.abs() <= clip.w + 2e-6);
                assert!(clip.z >= 0. && clip.z <= clip.w);
            }
        }
        let repeated = FrameViewsPlan::plan_for_renderer(
            &[request],
            [100, 80],
            &orbit,
            7,
            TemporalAaMode::Taa,
            8,
        )
        .unwrap();
        assert_eq!(
            repeated.views()[0].raster_jitter_pixels().map(f32::to_bits),
            phases[0]
        );
    }
}

#[test]
fn temporal_disabled_cad_and_strict_identity_keep_original_request_semantics() {
    let orbit = OrbitCamera::default();
    let camera = source(CanvasProjection::Orthographic {
        vertical_size: 3.,
        near: 0.1,
        far: 10.,
    });
    let game = request(
        "game",
        RenderCanvasProfile::Game,
        camera,
        PhysicalCanvasRect::new(0, 0, 80, 80),
    );
    let mut cad = request(
        "cad",
        RenderCanvasProfile::Cad,
        camera,
        PhysicalCanvasRect::new(80, 0, 80, 80),
    );
    cad.auxiliary_outputs.normal_roughness = true;
    let old = FrameViewsPlan::plan(&[game.clone(), cad.clone()], [160, 80], &orbit, 7).unwrap();
    let off = FrameViewsPlan::plan_for_renderer(
        &[game.clone(), cad.clone()],
        [160, 80],
        &orbit,
        7,
        TemporalAaMode::Disabled,
        u64::MAX,
    )
    .unwrap();
    assert!(!off.has_temporal_aa_views());
    for (actual, previous) in off.views().iter().zip(old.views()) {
        assert!(!actual.temporal_aa);
        assert_eq!(actual.raster_jitter_pixels(), [0.; 2]);
        assert_eq!(
            bits(actual.raster_camera().view_projection()),
            bits(previous.camera.view_projection())
        );
        assert_eq!(actual.auxiliary_outputs, previous.auxiliary_outputs);
    }
    let mixed = FrameViewsPlan::plan_for_renderer(
        &[game.clone(), cad],
        [160, 80],
        &orbit,
        7,
        TemporalAaMode::Taa,
        4,
    )
    .unwrap();
    let value = mixed.views()[1];
    assert!(!value.temporal_aa);
    assert_eq!(value.auxiliary_outputs, value.requested_auxiliary_outputs);
    assert_eq!(
        bits(value.raster_camera().view_projection()),
        bits(value.camera.view_projection())
    );
    // 全None旧相机入口也必须在TAA时严格拒绝重复/重叠，不能截断丢history身份。
    let mut inherited = game;
    inherited.view_camera = None;
    assert!(FrameViewsPlan::plan_for_renderer(
        &[inherited.clone(), inherited],
        [160, 80],
        &orbit,
        7,
        TemporalAaMode::Taa,
        0
    )
    .is_err());
    let empty =
        FrameViewsPlan::plan_for_renderer(&[], [160, 80], &orbit, 7, TemporalAaMode::Taa, 0)
            .unwrap();
    assert!(!empty.has_renderable_views() && !empty.has_temporal_aa_views());
    assert!(empty.auxiliary_outputs().is_empty());
}
