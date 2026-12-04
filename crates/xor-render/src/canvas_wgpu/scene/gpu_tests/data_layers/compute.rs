//! 真实线性/空间/LOD Compute输出；32位资格和original draw引用不能以图像代替。
use super::compute_observation::{verify_base, verify_lod};
use super::*;

#[test]
#[ignore = "真实GPU：bits0/16/31、ALL/NONE在两view的线性/空间/LOD目录完整过滤"]
fn data_layers_compute_all_integer_bits_and_original_source_order() {
    let context = fixture::context(false);
    let (mut scene, assets) = fixture::data();
    scene.objects[0].layers = CanvasLayerMask::from_bits(1);
    scene.objects[1].layers = CanvasLayerMask::from_bits(1 << 16);
    let mut third = scene.objects[0].clone();
    third.id = "high".into();
    third.position[0] = 0.3;
    third.layers = CanvasLayerMask::from_bits(1 << 31);
    scene.objects.push(third);
    for (label, spatial, lod) in [
        ("linear", false, false),
        ("spatial", true, false),
        ("lod", false, true),
    ] {
        let cfg = ProductionRendererConfig {
            gpu_spatial_visibility: spatial,
            gpu_mesh_lod: lod,
            ..fixture::config()
        };
        let mut renderer = fixture::renderer(&context, &scene, &assets, cfg);
        for mask in [1, 1 << 16, 1 << 31, u32::MAX, 0] {
            fixture::mask(&mut scene, mask);
            renderer.set_scene(&scene);
            let capture = fixture::draw(&mut renderer, &context);
            let name = format!("layers-{label}-{mask:08x}");
            fixture::save(&name, &renderer, &capture);
            assert!(renderer.diagnostics().capabilities.gpu_visibility);
            if spatial {
                assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
            }
            if lod {
                verify_lod(&context, &renderer, &scene, mask, &name);
            } else {
                verify_base(&context, &renderer, &scene, mask, &name);
            }
        }
        if spatial {
            super::compute_delta::verify(&mut renderer, &context, &mut scene, &assets, cfg);
            // 下一独立LOD路线仍使用原作者bit0成员，不让空间Delta缩弱其覆盖。
            scene
                .objects
                .iter_mut()
                .find(|object| object.id == "near")
                .unwrap()
                .layers = CanvasLayerMask::from_bits(1);
        }
    }
}
