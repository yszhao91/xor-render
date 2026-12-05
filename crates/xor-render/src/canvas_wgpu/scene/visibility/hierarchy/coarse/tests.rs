//! 真裁剪相机/Reverse-Z/TAA与root fail-open；packed ABI及联合图同源。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::{camera::OrbitCamera, views::FrameViewsPlan},
    production::{
        ProductionRendererConfig, SpatialCoarseGraphBuffer as Buffer,
        SpatialCoarseGraphLayout as Layout, SpatialMaintenanceMode, TemporalAaMode,
    },
};
#[test]
fn e89_coarse_current_view_aabb_and_packed_graph_keep_uncertain_roots() {
    for projection in [
        CanvasProjection::Perspective {
            vertical_fov_degrees: 60.,
            near: 0.1,
            far: 20.,
        },
        CanvasProjection::Orthographic {
            vertical_size: 5.,
            near: 0.1,
            far: 20.,
        },
    ] {
        let camera = CanvasSceneCamera {
            position: [0., 0., 5.],
            rotation_degrees: [0.; 3],
            target: Some([0.; 3]),
            up: Some([0., 1., 0.]),
            cull_mask: CanvasLayerMask::default_camera(),
            projection,
        };
        let request = RenderCanvasRequest {
            id: "e89-cropped".into(),
            rect: PhysicalCanvasRect::new(20, 10, 100, 100),
            profile: RenderCanvasProfile::Game,
            view_camera: Some(RenderViewCamera {
                camera,
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
            auxiliary_outputs: Default::default(),
            clear_color: [0.; 4],
        };
        let plan = FrameViewsPlan::plan(&[request], [80, 70], &OrbitCamera::default(), 1)
            .unwrap()
            .with_temporal_aa(TemporalAaMode::Taa, 3);
        let view = plan.views()[0];
        assert_eq!([view.rect.width, view.rect.height], [60, 60]);
        let volume = view_bounds::bounds(view).unwrap();
        // 独立实际GPU cull矩阵逆的近/中/远端点均在保守CPU包围盒内。
        let inverse = view.cull_view_projection().inverse();
        for z in [0., 0.5, 1.] {
            for y in [-1., 0., 1.] {
                for x in [-1., 0., 1.] {
                    let p = inverse * rcmg_game::Vec4::new(x, y, z, 1.);
                    let q = [p.x / p.w, p.y / p.w, p.z / p.w];
                    for axis in 0..3 {
                        assert!(f64::from(q[axis]) >= volume[0][axis]);
                        assert!(f64::from(q[axis]) <= volume[1][axis]);
                    }
                }
            }
        }
        let inside = super::super::SpatialNode {
            minimum: [0., 0., 0., 1.],
            maximum: [0., 0., 0., 1.],
            links: [0; 4],
        };
        assert!(view_bounds::intersects(inside, Some(volume)));
        let mut outside = inside;
        outside.minimum[0] = 100000.;
        outside.maximum[0] = 100001.;
        assert!(!view_bounds::intersects(outside, Some(volume)));
        outside.minimum[3] = 0.;
        assert!(view_bounds::intersects(outside, Some(volume)));
        outside.minimum[3] = 1.;
        outside.minimum[0] = f32::NAN;
        assert!(view_bounds::intersects(outside, Some(volume)));
        assert!(view_bounds::intersects(inside, None));
        let mut touching = inside;
        touching.minimum[0] = 1.;
        touching.maximum[0] = 1.;
        assert!(
            view_bounds::intersects(touching, Some([[0.; 3], [1.; 3]])),
            "精确接触面不能排除"
        );
    }
    let layout = Layout::new(
        Buffer {
            allocation_id: 3,
            logical_bytes: 512,
        },
        Buffer {
            allocation_id: 4,
            logical_bytes: 512 + 5 * 16 * 4,
        },
        4,
    )
    .unwrap();
    assert_eq!(layout.copy_ranges(), Some([[0, 24], [28, 484]]));
    assert!(Layout::new(layout.source().unwrap(), layout.source().unwrap(), 4).is_err());
    let config = ProductionRendererConfig {
        gpu_visibility: true,
        gpu_spatial_visibility: true,
        spatial_maintenance: SpatialMaintenanceMode::Incremental,
        ..Default::default()
    };
    let graph = crate::production::CompiledProductionGraph::compile(config)
        .unwrap()
        .with_spatial_coarse(config, std::sync::Arc::new(layout))
        .unwrap();
    assert!(graph.spatial_coarse_layout().enabled());
    let source = super::super::super::shader_source::source(true);
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    assert_eq!(std::mem::size_of::<super::super::SpatialNode>(), 48);
}
