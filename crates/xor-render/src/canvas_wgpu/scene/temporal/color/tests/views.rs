use super::super::super::view_key::{self, TemporalView};
use super::super::participant::{compatible, previous_color_view, uniform_for};
use crate::{
    canvas::{
        CanvasAuxiliaryOutputs, PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest,
        RenderViewCamera,
    },
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::{camera::OrbitCamera, views::FrameViewsPlan},
    production::TemporalAaMode,
};

fn request(id: &str, x: u32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: id.into(),
        rect: PhysicalCanvasRect::new(x, 0, 32, 32),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0; 4],
        auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
        view_camera: Some(RenderViewCamera {
            camera: CanvasSceneCamera {
                position: [0.0, 0.0, 8.0],
                target: Some([0.0; 3]),
                up: Some([0.0, 1.0, 0.0]),
                rotation_degrees: [0.0; 3],
                cull_mask: CanvasLayerMask::default_camera(),
                projection: CanvasProjection::Perspective {
                    vertical_fov_degrees: 60.0,
                    near: 0.1,
                    far: 100.0,
                },
            },
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    }
}
fn views(requests: &[RenderCanvasRequest], ordinal: u64) -> Vec<TemporalView> {
    view_key::views(
        &FrameViewsPlan::plan(requests, [96, 64], &OrbitCamera::default(), u32::MAX)
            .unwrap()
            .with_temporal_aa(TemporalAaMode::Taa, ordinal),
    )
}

#[test]
fn temporal_color_matches_logical_views_and_real_raster_metadata_without_jitter_resets() {
    let old = views(&[request("a", 0), request("b", 40)], 1);
    let now = views(&[request("b", 0), request("a", 40)], 2);
    let previous = previous_color_view(&now[0], &old).unwrap();
    assert_eq!((previous.slot, now[0].slot), (1, 0));
    assert_eq!(previous.key, now[0].key, "抖动不改semantic P16资格");
    assert_ne!(previous.vp, now[0].vp, "真实raster VP随相位变化");
    assert_ne!(previous.jitter, now[0].jitter);
    let uniform = uniform_for(&now[0], Some(previous), [96, 64], [96, 64]);
    assert_eq!(uniform.flags, [1, 1, 0, 0], "Preview不能套世界天空重投影");
    assert_eq!(uniform.previous_raster_view_projection, previous.vp);
    assert_eq!(
        uniform.current_inverse_raster_view_projection,
        now[0].inverse_vp
    );
    assert_eq!(uniform.current_rect, [0.0, 0.0, 32.0, 32.0]);
    assert_eq!(uniform.previous_rect, [40.0, 0.0, 32.0, 32.0]);
    assert_eq!(uniform.previous_depth_params, [0.1, 100.0, 0.0, 0.0]);
    assert_eq!(
        uniform.jitter,
        [
            now[0].jitter[0],
            now[0].jitter[1],
            previous.jitter[0],
            previous.jitter[1]
        ]
    );
    let mut hdr_current = now[0].clone();
    let mut hdr_previous = previous.clone();
    hdr_current.sky_history = true;
    hdr_previous.sky_history = true;
    assert_eq!(
        uniform_for(&hdr_current, Some(&hdr_previous), [96, 64], [96, 64]).flags[3],
        1
    );
    hdr_previous.sky_history = false;
    assert_eq!(
        uniform_for(&hdr_current, Some(&hdr_previous), [96, 64], [96, 64]).flags[3],
        0
    );
    for case in 0..4 {
        let mut rejected = old.clone();
        match case {
            0 => rejected[1].taa = false,
            1 => rejected[1].motion = false,
            2 => rejected[1].lod = !now[0].lod,
            _ => rejected[1].key.cut += 1,
        }
        assert!(previous_color_view(&now[0], &rejected).is_none());
    }
    let mut off = now[0].clone();
    off.taa = false;
    assert!(previous_color_view(&off, &old).is_none());
    assert_eq!(
        uniform_for(&off, None, [96, 64], [96, 64]).flags,
        [0, 0, 0, 0]
    );
    assert!(compatible(2, [96, 64], 2, [96, 64]));
    assert!(
        !compatible(3, [96, 64], 2, [96, 64]),
        "已获准冷shading修订断开颜色history"
    );
    assert!(
        !compatible(2, [96, 65], 2, [96, 64]),
        "atlas resize不能拷贝不同容量旧纹理"
    );
    let mut ortho = request("ortho", 0);
    ortho.view_camera.as_mut().unwrap().camera.projection = CanvasProjection::Orthographic {
        vertical_size: 4.0,
        near: 0.1,
        far: 100.0,
    };
    let orthographic = views(&[ortho], 3);
    let uniform = uniform_for(&orthographic[0], Some(&orthographic[0]), [96, 64], [96, 64]);
    assert_eq!(uniform.flags[0], 1, "正交表面可保history");
    assert_eq!(uniform.flags[3], 0, "正交天空明确current-only");
}

#[test]
fn cloud_trace_uses_accepted_phase_across_wrap_and_rejects_lightning() {
    use super::super::CloudHistory;
    let mut old = views(&[request("cloud", 0)], 1).remove(0);
    let mut now = old.clone();
    let mut cloud = CloudHistory {
        eye_m: [4., 7., 5.],
        layer: [1000., 600., 0.7, 0.6],
        phase_m: [307199., 10.],
        flash: 0.,
        sun: [0., 1., 0.],
        surface: [0.; 4],
        steps: 16,
    };
    old.cloud = Some(cloud);
    cloud.phase_m = [-307199., 7.];
    now.cloud = Some(cloud);
    let uniform = |a: &TemporalView| uniform_for(a, Some(&old), [96, 64], [96, 64]);
    assert_eq!(uniform(&now).flags[3], 2);
    assert_eq!(uniform(&now).current_host, [4., 7., 5., 1300.]);
    assert_eq!(uniform(&now).previous_host, [2., 0., -3., 0.]);
    let mut slow = now.cloud.unwrap();
    slow.phase_m[1] = 10.;
    now.cloud = Some(slow);
    let reuse = |v: &TemporalView| {
        super::super::transport::reusable(v.cloud.unwrap(), old.cloud.unwrap(), &uniform(v))
    };
    assert!(reuse(&now));
    for edit in [
        (|c: &mut CloudHistory| c.steps = 8) as fn(&mut CloudHistory),
        |c| c.sun[0] += 0.01,
        |c| c.eye_m[2] += 1.,
        |c| c.surface[0] += 0.1,
        |c| c.phase_m[1] += 3.,
        |c| c.layer[0] += 1.,
    ] {
        let mut changed = now.clone();
        edit(changed.cloud.as_mut().unwrap());
        assert!(!reuse(&changed));
    }
    now.cloud.as_mut().unwrap().flash = 0.8;
    assert!(!reuse(&now));
    assert_eq!(uniform(&now).flags[3], 0);
    now.cloud = None;
    assert_eq!(uniform(&now).flags[3], 0);
}
