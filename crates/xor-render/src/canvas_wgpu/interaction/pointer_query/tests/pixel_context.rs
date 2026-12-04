//! 原只读对象遍历与有限相机射线真实消费像素上下文；不宣称native窄相已接通。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest},
    canvas_scene::CanvasPixelQueryContext,
};

#[test]
fn pixel_query_uses_real_viewport_dpi_radius_and_preserves_original_owner_and_near_far() {
    let camera = camera(40.);
    let scene = CanvasSceneSnapshot {
        objects: vec![sphere(0.)],
        ..Default::default()
    };
    for scale in [1., 1.5, 2.] {
        let view = RenderCanvasRequest {
            id: "pixel-view".into(),
            rect: PhysicalCanvasRect::new(20, 40, (1200. * scale) as u32, (800. * scale) as u32),
            profile: RenderCanvasProfile::Cad,
            clear_color: [0.; 4],
            auxiliary_outputs: Default::default(),
            view_camera: None,
        };
        let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], scale, 6.).unwrap();
        let query = pointer_target_with_pixel_context(camera, &scene, &context);
        let original = pointer_target(camera, &scene, [0.5; 2], 1.5);
        assert_eq!(query.picked_object_id, original.picked_object_id);
        assert_eq!(query.picked_world_position, original.picked_world_position);
        assert_eq!(query.selection_ray, original.selection_ray);
        assert_eq!(query.pointer_pixel_context, Some(context));
        assert!(!query.selection_requested);
        let center = query.selection_ray.unwrap();
        let adjacent = query.selection_tolerance_ray.unwrap();
        // Orthographic vertical_size=8；6逻辑像素/800逻辑高，独立解析世界半径=.06。
        assert!((adjacent.origin[0] - center.origin[0] - 0.06).abs() < 1.0e-4);
        assert_eq!(adjacent.maximum_distance, center.maximum_distance);
        assert_eq!(adjacent.direction, center.direction);
        assert_eq!(original.pointer_pixel_context, None);
        assert_eq!(original.selection_tolerance_ray, None);
    }
}
