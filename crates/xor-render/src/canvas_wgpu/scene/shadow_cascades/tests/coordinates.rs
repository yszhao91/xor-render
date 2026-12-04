use super::*;
use crate::canvas_wgpu::scene::{lighting::SceneLighting, shadow_families::ShadowFamilyState};

#[test]
fn clipped_cascade_starts_on_its_own_texel_grid() {
    let lens = views(perspective(), [1.0, 2.0, 5.0], [1.0, 2.0, 0.0]);
    let camera = lens.views()[0].camera;
    let original = camera.frustum_slice(0.1, 26.0).unwrap();
    let mut requests = lens.requests().to_vec();
    requests[0].rect.x = 140;
    let clipped = FrameViewsPlan::plan(&requests, [170, 90], &OrbitCamera::default(), u32::MAX)
        .unwrap()
        .views()[0]
        .camera
        .frustum_slice(0.1, 26.0)
        .unwrap();
    let fit = |slice, prior| {
        fit::prepare(
            slice,
            [-0.3, -0.5, -1.0],
            None,
            1024,
            ShadowCascadeSettings::default(),
            prior,
        )
        .unwrap()
    };
    let before = fit(original, None);
    let cold = fit(clipped, None);
    let transitioned = fit(clipped, Some(before.anchor));
    assert_ne!(before.bias_texel[0], cold.bias_texel[0]);
    assert_eq!(transitioned.matrix, cold.matrix);
}

#[test]
fn world_rebase_preserves_grid_and_camera_cut_starts_fresh() {
    let render = |prior: &FrameShadowGeometryPlan, offset: [f32; 3], motion: f32, cut| {
        let camera = [motion - offset[0], 2. - offset[1], 5. - offset[2]];
        let target = [camera[0], camera[1], camera[2] - 3.];
        let first = views(perspective(), camera, target);
        let mut requests = first.requests().to_vec();
        requests[0].view_camera.as_mut().unwrap().cut_revision = cut;
        let views =
            FrameViewsPlan::plan(&requests, [170, 90], &OrbitCamera::default(), u32::MAX).unwrap();
        let budget = ResourceBudget::with_initial(u64::MAX, 0).0;
        let families = ShadowFamilyState::default()
            .plan(
                &wgpu::Limits::default(),
                &views,
                ShadowQuality::Low,
                DirectionalShadowMode::Cascades2,
                &budget,
            )
            .unwrap();
        prior
            .prepare(
                &views,
                &families,
                SceneLighting::default(),
                None,
                ShadowCascadeSettings::default(),
            )
            .unwrap()
    };
    let initial = render(&FrameShadowGeometryPlan::default(), [0.; 3], 0., 1);
    let mut before = render(&initial, [0.; 3], 0.017, 1);
    let offset = [16.0, -32.0, 4.0];
    let receiver = [1., 0., -1.];
    let uv = shadow_texels(
        before.families()[0].params.light_view_projections[0],
        receiver,
    );
    before.reset_anchors(Some(offset.map(|x| -f64::from(x))));
    let after = render(&before, offset, 0.017, 1);
    let local = std::array::from_fn(|i| receiver[i] - f64::from(offset[i]));
    let rebased = shadow_texels(after.families()[0].params.light_view_projections[0], local);
    assert!((0..2).all(|i| (rebased[i] - uv[i]).abs() < 0.002));
    let cut = render(&after, offset, 3.761, 2);
    let cold = render(&FrameShadowGeometryPlan::default(), offset, 3.761, 2);
    assert_eq!(
        cut.families()[0].params.light_view_projections,
        cold.families()[0].params.light_view_projections
    );
}
