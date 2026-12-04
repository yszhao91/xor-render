//! 相同Scene四个实际相机分别对单view fresh；主图/透明/灯与间接输出共同核对。
use super::*;
use crate::production::SpatialAaMode;

#[test]
#[ignore = "真实GPU：四独立相机在linear/spatial/LOD的主图与Args/visible匹配逐view fresh"]
fn independent_views_compute_raster_transparency_and_light_math_match_single_view() {
    let context = fixture::context(false);
    let (mut scene, assets) = fixture::data();
    // 本分支让三个非CAD view实际执行LOD；交互/工具另在同批post_m1合同覆盖。
    scene
        .objects
        .iter_mut()
        .for_each(|object| object.selected = false);
    let mut requests = fixture::views();
    // 原高度60只保留底部50像素；真实VP必须crop而非拿clipped aspect重算作者相机。
    requests[2].rect.height = 60;
    for (label, spatial, lod) in [
        ("linear", false, false),
        ("spatial", true, false),
        ("lod", false, true),
    ] {
        let config = ProductionRendererConfig {
            gpu_spatial_visibility: spatial,
            ..fixture::config(lod, false, SpatialAaMode::Disabled)
        };
        let mut shared = fixture::renderer(&context, &scene, &assets, config);
        let actual = fixture::draw(&mut shared, &context, &requests);
        fixture::save(&format!("e50-{label}-four-shared"), &shared, &actual);
        assert_eq!(shared.scene.local_lighting.views.len(), 4);
        assert!(shared
            .scene
            .local_lighting
            .depths
            .iter()
            .all(Option::is_some));
        let observed = super::compute_observation::Snapshot::read(
            &context,
            &shared,
            &format!("e50-{label}-shared"),
        );
        for (slot, request) in requests.iter().enumerate() {
            let mut single = fixture::renderer(&context, &scene, &assets, config);
            let reference = fixture::draw(&mut single, &context, std::slice::from_ref(request));
            let name = format!("e50-{label}-view{slot}");
            fixture::equal_rect(&name, &actual, &reference, request.rect);
            if request.profile != RenderCanvasProfile::Cad {
                let reference = super::compute_observation::Snapshot::read(
                    &context,
                    &single,
                    &format!("{name}-fresh"),
                );
                observed.compare_view(&reference, slot);
                if lod {
                    assert!(shared.scene.lod_active_views[slot]);
                }
            }
        }
    }
}
