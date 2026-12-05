//! 实际两族/2与4级/两实例路线；保守direct是独立光栅与图像参考。
use super::{fixture as f, *};
use crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey;

#[test]
#[ignore = "真实GPU：CSM两族2/4级、Mask/分页与独立caster、direct/Attributes和稳定/裁剪帧"]
fn cascaded_shadow_routes_match_direct_paged_raster_and_attributes() {
    let (scene, assets) = f::scene();
    let views = f::requests(&scene);
    for attributes in [false, true] {
        let ctx = f::context(attributes);
        for mode in [
            DirectionalShadowMode::Cascades2,
            DirectionalShadowMode::Cascades4,
        ] {
            let k = mode.cascade_count();
            let mut config = f::config(mode, true);
            config.gpu_mesh_lod = !attributes;
            eprintln!("CSM路线 attributes={attributes} K={k} actual构造开始");
            let mut actual = f::renderer(&ctx, &scene, &assets, config);
            eprintln!("CSM路线 actual构造完成，reference构造开始");
            let mut reference = f::renderer(&ctx, &scene, &assets, f::config(mode, false));
            eprintln!("CSM路线 reference构造完成，actual绘制开始");
            let pending = f::encode(&mut actual, &ctx, &views).unwrap();
            eprintln!("CSM路线 actual编码完成，submit/readback开始");
            let a = pending.submit(&ctx);
            eprintln!("CSM路线 actual绘制完成，reference绘制开始");
            let b = f::draw(&mut reference, &ctx, &views);
            eprintln!("CSM路线 reference绘制完成");
            let label = format!("e58-routing-attributes{attributes}-k{k}");
            f::equal(&label, &a, &b);
            f::save(&format!("{label}-recorded"), &actual, &a);
            assert!(actual.scene.geometry_pages.memory().page_count >= 2);
            observation::material(&actual, &ctx, &label);
            let uniforms = inspect(&actual, &reference, &ctx, &label, 2, k);
            if attributes {
                assert!(actual.scene.shadow_casters.is_none());
            } else {
                assert!(
                    actual.scene.visibility.is_none(),
                    "主图LOD不能禁用独立级联caster"
                );
                observation::caster(&actual, &ctx, &scene, &views, &label, &uniforms);
            }
            let owned = actual
                .scene
                .shadow_casters
                .as_ref()
                .map(|c| c.test_resources());
            let old_binding = actual.scene.pipelines.test_shadow_raster_binding(
                &actual.scene.shadow_families,
                ShadowSliceKey {
                    family_slot: 0,
                    cascade_index: 0,
                },
            );
            let stable = f::draw(&mut actual, &ctx, &views);
            f::equal(&format!("{label}-stable"), &stable, &a);
            let new_binding = actual.scene.pipelines.test_shadow_raster_binding(
                &actual.scene.shadow_families,
                ShadowSliceKey {
                    family_slot: 0,
                    cascade_index: 0,
                },
            );
            assert_eq!(old_binding.0, new_binding.0, "稳态私有Raster BG必须复用");
            if let Some(old) = &owned {
                let new = actual
                    .scene
                    .shadow_casters
                    .as_ref()
                    .unwrap()
                    .test_resources();
                assert!(old
                    .iter()
                    .zip(&new)
                    .all(|((a, l), (b, m))| a == b && l.same_allocation(m)));
            }
            subtexel(&mut actual, &mut reference, &ctx, &views, &label, &uniforms);
            // 首请求全屏外，第二被右边裁剪；实际压紧到slot0/family0。
            let mut clipped = views.clone();
            clipped[0].rect = PhysicalCanvasRect::new(200, 0, 64, 64);
            clipped[1].rect = PhysicalCanvasRect::new(110, 0, 64, 64);
            let mut fresh = f::renderer(&ctx, &scene, &assets, f::config(mode, false));
            let a = f::draw(&mut actual, &ctx, &clipped);
            let b = f::draw(&mut fresh, &ctx, &clipped);
            f::equal(&format!("{label}-clipped-dense-slot0"), &a, &b);
            assert_eq!(actual.scene.shadow_families.resource_count(), 1);
            assert_eq!(
                actual
                    .scene
                    .shadow_families
                    .families()
                    .next()
                    .unwrap()
                    .representative_view,
                0
            );
            let uniforms = inspect(&actual, &fresh, &ctx, &format!("{label}-clipped"), 1, k);
            if !attributes {
                observation::caster(
                    &actual,
                    &ctx,
                    &scene,
                    &clipped,
                    &format!("{label}-clipped"),
                    &uniforms,
                );
            }
        }
    }
}

fn inspect(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    label: &str,
    families: u32,
    k: u32,
) -> Vec<Vec<u32>> {
    let mut rows = Vec::new();
    for family in 0..families {
        for cascade in 0..k {
            let key = ShadowSliceKey {
                family_slot: family,
                cascade_index: cascade,
            };
            let a = observation::depth(
                actual,
                ctx,
                key,
                &format!("{label}-f{family}-c{cascade}-actual"),
                true,
            );
            let b = observation::depth(
                reference,
                ctx,
                key,
                &format!("{label}-f{family}-c{cascade}-direct"),
                true,
            );
            assert_eq!(a, b, "每实际layer的97×65 min原件严格相等");
            let row = observation::uniforms(
                actual,
                ctx,
                key,
                &format!("{label}-f{family}-c{cascade}-uniform400"),
            );
            assert_eq!(&row[96..100], &[k, 1024, 0, 0]);
            assert_eq!(row[91], 0);
            assert!(row[..96].iter().all(|&v| f32::from_bits(v).is_finite()));
            if cascade == 0 {
                rows.push(row);
            } else {
                assert_eq!(row, rows[family as usize]);
            }
        }
    }
    rows
}

fn subtexel(
    actual: &mut WgpuCanvasRenderer,
    reference: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    original: &[RenderCanvasRequest],
    label: &str,
    old: &[Vec<u32>],
) {
    let mut views = original.to_vec();
    let step = f32::from_bits(old[1][72]) * 0.125;
    let camera = &mut views[1].view_camera.as_mut().unwrap().camera;
    camera.position[0] += step;
    camera.target.as_mut().unwrap()[0] += step;
    let a = f::draw(actual, ctx, &views);
    let b = f::draw(reference, ctx, &views);
    f::equal(&format!("{label}-subtexel"), &a, &b);
    let row = observation::uniforms(
        actual,
        ctx,
        ShadowSliceKey {
            family_slot: 1,
            cascade_index: 0,
        },
        &format!("{label}-subtexel-uniform400"),
    );
    let k = row[96] as usize;
    for cascade in 0..k {
        // pose-free XY半径不依相机平移；snap跨边界可有一texel阶跃，不冒称阴影像素不变。
        for word in [0, 1, 4, 5, 8, 9] {
            assert_eq!(row[cascade * 16 + word], old[1][cascade * 16 + word]);
        }
    }
    f::json(
        &format!("{label}-subtexel-observation"),
        serde_json::json!({"actual_camera_translation":step,
        "world_texel":f32::from_bits(old[1][72]),"before_words":old[1],"after_words":row,
        "evidence":"固定作者投影/朝向下XY线性部分不变；平移原件保留，不声明所有Shadow像素bit稳定"}),
    );
}
