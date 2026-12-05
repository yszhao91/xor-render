//! 一个真实GPU综合合同；主阴影采样、七层、两入口与生命周期共同执行。
use super::*;
use crate::{
    canvas_scene::{
        CanvasGizmoMode, CanvasLightKind, CanvasProjection, CanvasSceneCamera, CanvasSceneLight,
        CanvasShadowCasterPolicy,
    },
    canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError},
    production::*,
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod author_mask;
mod fixture;
mod lifecycle;
mod multi_draw;
mod observation;
mod physical_alias;
mod terrain_patch_clip;
use fixture as f;
#[test]
#[ignore = "真实GPU：Spot/Point深度数组与实际照明、Mask/两入口、旧owner及取消"]
fn e82_point_spot_actual_arrays_receiver_masks_and_original_lifetimes() {
    for attributes in [false, true] {
        let ctx = super::data_layers::fixture::context(attributes);
        let (source, assets) = f::data();
        let mut actual = f::renderer(&ctx, &source, &assets, attributes, 128 * 1024 * 1024);
        let shadow = f::draw(&mut actual, &ctx);
        let snapshot = actual.scene.local_shadows.lighting_snapshot().unwrap();
        let d = actual.scene.local_shadows.diagnostics();
        assert_eq!(
            (
                d.requested_families,
                d.selected_families,
                d.selected_faces,
                d.actual_resolution
            ),
            (2, 2, 7, 128)
        );
        let depth = observation::depth(
            snapshot.test_texture(),
            &ctx,
            &format!("e82-local-seven-faces-attributes-{attributes}-opaque"),
        );
        assert_eq!(depth.len(), 7);
        for face in &depth {
            assert!(face
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
            assert!(face.iter().any(|v| *v < 1.0), "六面与Spot均有真实投影几何");
        }
        let mut unshadowed = source.clone();
        for l in &mut unshadowed.lights {
            l.local_shadow.enabled = false;
        }
        let mut reference = f::renderer(&ctx, &unshadowed, &assets, attributes, 128 * 1024 * 1024);
        let bright = f::draw(&mut reference, &ctx);
        assert!(
            shadow.hdr != bright.hdr,
            "实际局部阴影必须改变真实接收面的HDR"
        );
        assert!(observation::darkened(&shadow.hdr, &bright.hdr) > 16);
        for l in &mut unshadowed.lights {
            l.local_shadow.enabled = true;
            l.shadow_caster_mask = crate::canvas_scene::CanvasLayerMask::NONE;
        }
        reference.set_scene(&unshadowed);
        let masked = f::draw(&mut reference, &ctx);
        assert_eq!(
            masked.hdr, bright.hdr,
            "cast mask独立于illumination，0caster完全回到原直接照明"
        );
        let mut alpha_zero = source.clone();
        alpha_zero.objects[5].material.inline_surface.base_color[3] = 0.0;
        reference.set_scene(&alpha_zero);
        f::draw(&mut reference, &ctx);
        let alpha_owner = reference.scene.local_shadows.lighting_snapshot().unwrap();
        let alpha_depth = observation::depth(
            alpha_owner.test_texture(),
            &ctx,
            &format!("e82-local-seven-faces-attributes-{attributes}-alpha-zero"),
        );
        assert!(
            alpha_depth[4].iter().all(|d| *d == 1.0),
            "实际Mask alpha0不能继续遮挡Point的+Z面"
        );
        drop(alpha_owner);
        if !attributes {
            assert_eq!(
                actual
                    .scene
                    .local_shadows
                    .test_caster_resources()
                    .unwrap()
                    .len(),
                7
            );
        } else {
            assert!(actual.scene.local_shadows.test_caster_resources().is_none());
        }
        super::image::save(
            &format!("e82-local-shadow-attributes-{attributes}"),
            "rgba16f",
            &shadow.hdr,
        );
        drop(snapshot);
        drop(reference);
        lifecycle::check(&ctx, actual, &source, &assets, attributes);
    }
}
