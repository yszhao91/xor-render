//! 合并纯数学合同；真实layer/过渡图像/旧host证明由Root集中GPU验收。
mod coordinates;
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::{camera::OrbitCamera, resource_budget::ResourceBudget, views::FrameViewsPlan},
    production::{DirectionalShadowMode, ShadowCascadeSettings, ShadowQuality},
};

fn views(projection: CanvasProjection, position: [f32; 3], target: [f32; 3]) -> FrameViewsPlan {
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "csm-view".into(),
        rect: PhysicalCanvasRect::new(10, 5, 200, 100),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        view_camera: Some(RenderViewCamera {
            visibility_distance: Default::default(),
            camera: CanvasSceneCamera {
                cull_mask: CanvasLayerMask::default_camera(),
                position,
                target: Some(target),
                up: Some([0.0, 1.0, 0.0]),
                rotation_degrees: [0.0; 3],
                projection,
            },
            cut_revision: 0,
        }),
    };
    FrameViewsPlan::plan(&[request], [170, 90], &OrbitCamera::default(), u32::MAX).unwrap()
}
fn perspective() -> CanvasProjection {
    CanvasProjection::Perspective {
        vertical_fov_degrees: 60.0,
        near: 0.1,
        far: 100.0,
    }
}

#[test]
fn original_and_cropped_projection_share_world_corners_and_pose_free_shape_for_both_lenses() {
    for projection in [
        perspective(),
        CanvasProjection::Orthographic {
            vertical_size: 20.0,
            near: 0.1,
            far: 100.0,
        },
    ] {
        let first = views(projection, [0.0, 0.0, 5.0], [0.0, 0.0, 0.0]);
        let second = views(projection, [5.0, 2.0, 0.0], [0.0, 0.0, 0.0]);
        let camera = first.views()[0].camera;
        let slice = camera.frustum_slice(1.0, 10.0).unwrap();
        assert_eq!(
            slice.view_corners,
            second.views()[0]
                .camera
                .frustum_slice(1.0, 10.0)
                .unwrap()
                .view_corners
        );
        for (index, point) in slice.world_corners.into_iter().enumerate() {
            let uv = camera.project_world(point.map(|v| v as f32)).unwrap();
            let expected = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]][index % 4];
            assert!((uv[0] - expected[0]).abs() < 0.0001 && (uv[1] - expected[1]).abs() < 0.0001);
        }
        assert!(camera.frustum_slice(0.0, 10.0).is_err());
    }
}

#[test]
fn csm_split_overlap_and_stable_square_cover_upstream_root_before_publication() {
    let settings = ShadowCascadeSettings::default();
    let first = views(perspective(), [0.0, 0.0, 5.0], [0.0, 0.0, 0.0]);
    let splits = split::prepare(first.views()[0].camera, 4, settings).unwrap();
    assert!(splits.far.windows(2).all(|p| p[0] < p[1]));
    assert_eq!(splits.fit_near[1], splits.blend_start[0]);
    assert!(splits.fit_near[1] < splits.far[0]);
    let second = views(perspective(), [5.0, 2.0, 0.0], [0.0, 0.0, 0.0]);
    let root = crate::canvas_wgpu::scene::bounds::SceneAabb {
        minimum: [-2.0, -500.0, -5.0],
        maximum: [2.0, 500.0, 5.0],
        occlusion_padding: None,
    };
    let a = fit::prepare(
        first.views()[0]
            .camera
            .frustum_slice(splits.near, splits.far[0])
            .unwrap(),
        [0.0, -1.0, 0.0],
        Some(root),
        1024,
        settings,
        None,
    )
    .unwrap();
    let b = fit::prepare(
        second.views()[0]
            .camera
            .frustum_slice(splits.near, splits.far[0])
            .unwrap(),
        [0.0, -1.0, 0.0],
        Some(root),
        1024,
        settings,
        Some(a.anchor),
    )
    .unwrap();
    for column in 0..3 {
        assert_eq!(&a.matrix[column][..2], &b.matrix[column][..2]);
    }
    let depth = a.matrix[1][2] * 500.0 + a.matrix[3][2];
    assert!((0.0..1.0).contains(&depth));
    let budget = ResourceBudget::with_initial(u64::MAX, 0).0;
    let families = crate::canvas_wgpu::scene::shadow_families::ShadowFamilyState::default()
        .plan(
            &wgpu::Limits::default(),
            &first,
            ShadowQuality::Low,
            DirectionalShadowMode::Cascades4,
            &budget,
        )
        .unwrap();
    let mut invalid = settings;
    invalid.max_distance = 0.05;
    assert!(
        FrameShadowGeometryPlan::default()
            .prepare(
                &first,
                &families,
                crate::canvas_wgpu::scene::lighting::SceneLighting::default(),
                Some(root),
                invalid
            )
            .is_err()
    );
    assert_eq!(std::mem::size_of::<ShadowCsmParams>(), 400);
    assert_eq!(std::mem::offset_of!(ShadowCsmParams, bias_texel), 288);
    assert_eq!(std::mem::offset_of!(ShadowCsmParams, counts), 384);
    assert_eq!(std::mem::size_of::<ShadowSliceSelector>(), 16);
    // 当前获准目录压紧离屏请求，首项离屏后实际view仍是slot0，不能假造slot1。
    let mut requests = first.requests().to_vec();
    let mut offscreen = requests[0].clone();
    offscreen.id = "offscreen-first".into();
    offscreen.rect.x = 1000;
    requests.insert(0, offscreen);
    let clipped =
        FrameViewsPlan::plan(&requests, [170, 90], &OrbitCamera::default(), u32::MAX).unwrap();
    assert_eq!(clipped.views().len(), 1);
    assert_eq!(clipped.views()[0].output_slot, 0);
    let families = crate::canvas_wgpu::scene::shadow_families::ShadowFamilyState::default()
        .plan(
            &wgpu::Limits::default(),
            &clipped,
            ShadowQuality::Low,
            DirectionalShadowMode::Cascades4,
            &budget,
        )
        .unwrap();
    let geometry = FrameShadowGeometryPlan::default()
        .prepare(
            &clipped,
            &families,
            crate::canvas_wgpu::scene::lighting::SceneLighting::default(),
            Some(root),
            settings,
        )
        .unwrap();
    assert_eq!(geometry.families().len(), 1);
    assert_eq!(geometry.caster_routes().count(), 4);
}

// 在同一套矩阵上验证远处世界平移、太阳转动以及跨格行走。
#[test]
fn moving_light_keeps_receiver_grid_phase_local_at_large_world_offsets() {
    let lens = views(perspective(), [0.0, 0.0, 5.0], [0.0, 0.0, 0.0]);
    let slice = lens.views()[0].camera.frustum_slice(0.1, 26.0).unwrap();
    let offset = [-4045.9, 133.84, -2858.12];
    let mut shifted = slice;
    for point in &mut shifted.world_corners {
        for k in 0..3 {
            point[k] += offset[k];
        }
    }
    let local_point = [1.5, 0.0, -3.0];
    let remote_point = std::array::from_fn(|k| local_point[k] + offset[k]);
    let mut history = [None; 2];
    for step in 0..120 {
        let angle = 0.56 + f64::from(step) * 0.000087;
        let direction = [angle.cos() as f32, -angle.sin() as f32, -0.18];
        let mut sample = [[0.; 2]; 2];
        for (i, (frustum, point)) in [(slice, local_point), (shifted, remote_point)]
            .into_iter()
            .enumerate()
        {
            let fitted = fit::prepare(
                frustum,
                direction,
                None,
                2048,
                ShadowCascadeSettings::default(),
                history[i],
            )
            .unwrap();
            history[i] = Some(fitted.anchor);
            sample[i] = shadow_texels(fitted.matrix, point);
        }
        for i in 0..2 {
            assert!(
                (sample[0][i] - sample[1][i]).abs() < 0.025,
                "平移世界不能改变近处阴影相位 {:?}",
                sample
            );
        }
    }
}

fn shadow_texels(matrix: [[f32; 4]; 4], point: [f64; 3]) -> [f64; 2] {
    std::array::from_fn(|i| {
        (f64::from(matrix[3][i])
            + (0..3)
                .map(|k| f64::from(matrix[k][i]) * point[k])
                .sum::<f64>())
            * 1024.
    })
}

#[test]
fn walking_across_shadow_grid_transports_only_whole_texels() {
    let lens = views(perspective(), [0.0, 0.0, 5.0], [0.0, 0.0, 0.0]);
    let mut slice = lens.views()[0].camera.frustum_slice(0.1, 26.0).unwrap();
    let world_point = [-4045.9, 133.84, -2858.12];
    for p in &mut slice.world_corners {
        for k in 0..3 {
            p[k] += world_point[k];
        }
    }
    let mut previous = None;
    let mut first = None;
    for _ in 0..120 {
        let fit = fit::prepare(
            slice,
            [0.837, -0.516, 0.18],
            None,
            2048,
            ShadowCascadeSettings::default(),
            previous,
        )
        .unwrap();
        let xy = shadow_texels(fit.matrix, world_point);
        let origin = *first.get_or_insert(xy);
        for k in 0..2 {
            let distance = xy[k] - origin[k];
            assert!((distance - distance.round()).abs() < 0.025);
        }
        previous = Some(fit.anchor);
        for p in &mut slice.world_corners {
            p[0] += 0.017;
            p[2] += 0.013;
        }
    }
    let origin = first.unwrap();
    let end = fit::prepare(
        slice,
        [0.837, -0.516, 0.18],
        None,
        2048,
        ShadowCascadeSettings::default(),
        previous,
    )
    .unwrap();
    assert!((shadow_texels(end.matrix, world_point)[0] - origin[0]).abs() > 1.);
}
