//! 真正物理viewport与DPI的单位合同，不借归一化常数猜测半径。
use super::*;
use crate::canvas::{PhysicalCanvasRect, RenderCanvasProfile};

fn view(width: u32, height: u32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "pixel-context-view".into(),
        rect: PhysicalCanvasRect::new(20, 40, width, height),
        profile: RenderCanvasProfile::Cad,
        clear_color: [0.; 4],
        auxiliary_outputs: Default::default(),
        view_camera: None,
    }
}
#[test]
fn pixel_context_preserves_dpi_physical_pointer_and_explicit_logical_radius() {
    for scale in [1., 1.5, 2.] {
        for (width, height) in [(1200., 800.), (900., 1200.)] {
            let view = view((width * scale) as u32, (height * scale) as u32);
            let context = CanvasPixelQueryContext::try_new(&view, [0.5, 0.25], scale, 6.).unwrap();
            assert_eq!(context.physical_radius(), 6. * scale);
            assert_eq!(
                context.physical_pointer(),
                [width * scale * 0.5, height * scale * 0.25]
            );
            let physical_dx = (context.adjacent_pointer()[0] - 0.5) * view.rect.width as f32;
            assert!((physical_dx - 6. * scale).abs() < 1.0e-3);
            assert_eq!(context.scale_factor(), scale);
            assert!(context.matches_view(&view));
        }
    }
}
#[test]
fn pixel_context_rejects_invalid_units_pointer_and_empty_view_without_clamping() {
    let view = view(800, 600);
    for scale in [0., -1., f32::NAN, f32::INFINITY] {
        assert_eq!(
            CanvasPixelQueryContext::try_new(&view, [0.5; 2], scale, 6.),
            Err(CanvasPixelContextError::InvalidUnits)
        );
    }
    for radius in [-1., f32::NAN, f32::INFINITY] {
        assert_eq!(
            CanvasPixelQueryContext::try_new(&view, [0.5; 2], 1., radius),
            Err(CanvasPixelContextError::InvalidUnits)
        );
    }
    for pointer in [[f32::NAN, 0.5], [-0.01, 0.5], [1.01, 0.5]] {
        assert_eq!(
            CanvasPixelQueryContext::try_new(&view, pointer, 1., 6.),
            Err(CanvasPixelContextError::InvalidPointer)
        );
    }
    let mut empty = view.clone();
    empty.rect.width = 0;
    assert_eq!(
        CanvasPixelQueryContext::try_new(&empty, [0.5; 2], 1., 6.),
        Err(CanvasPixelContextError::EmptyViewport)
    );
}
#[test]
fn pixel_context_detects_view_resize_and_keeps_aperture_neighbor_outside_clip() {
    let view = view(800, 600);
    let context = CanvasPixelQueryContext::try_new(&view, [1., 0.5], 2., 6.).unwrap();
    assert!(context.adjacent_pointer()[0] > 1.);
    let mut other = view.clone();
    other.id.push_str("-other");
    assert!(!context.matches_view(&other));
    other = view.clone();
    other.rect.width += 1;
    assert!(!context.matches_view(&other));
    assert_eq!(context.view_id(), view.id);
    assert_eq!(context.rect(), view.rect);
}
