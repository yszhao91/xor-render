//! 同一batch不同光照层，所有直接光入口与实际整数载荷。
use super::{fixture as f, *};

#[test]
#[ignore = "真实GPU：全32位直接光/Uniform4/Storage与Attributes及Opaque/Mask独立投射"]
fn light_layers_all_paths_and_directional_shadow_are_integer() {
    for attributes in [false, true] {
        let context = f::context(attributes);
        for directional in [0, 1 << 31, u32::MAX] {
            let (mut scene, assets) = f::data();
            scene.lights[0].illumination_mask = CanvasLayerMask::from_bits(directional);
            let config = ProductionRendererConfig {
                gpu_occlusion_producer: !attributes,
                gpu_spatial_visibility: !attributes && directional == u32::MAX,
                ..f::config()
            };
            let mut renderer = f::renderer(&context, &scene, &assets, config);
            let actual = f::draw(&mut renderer, &context);
            let label = format!("e51-path-attrs{attributes}-direction{directional:08x}");
            f::save(&label, &renderer, &actual);
            assert!(
                renderer
                    .scene
                    .mesh
                    .batches
                    .iter()
                    .any(|batch| batch.instances.len() >= 2),
                "同batch必须有不同membership实例"
            );
            super::observation::payload(&renderer, &context, &scene, &label, attributes);
            super::uniform_probe::verify(&renderer, &context, &scene, &label);
            for (index, bits) in f::MEMBERS.into_iter().enumerate() {
                let mut filtered = scene.clone();
                filtered
                    .lights
                    .retain(|light| light.illumination_mask.bits() & bits != 0);
                for object in &mut filtered.objects {
                    object.lighting_layers = CanvasLayerMask::ALL;
                }
                let mut reference = f::renderer(&context, &filtered, &assets, config);
                let expected = f::draw(&mut reference, &context);
                f::equal_object(&format!("{label}-object{index}"), &actual, &expected, index);
            }
            let initial_depth = (!attributes).then(|| {
                super::observation::m1(&renderer, &context, &format!("{label}-m1-before"))
            });
            let initial_args = (!attributes).then(|| {
                super::observation::base_args(&renderer, &context, &format!("{label}-args-before"))
            });
            let spatial_owners = config.gpu_spatial_visibility.then(|| {
                renderer
                    .scene
                    .visibility
                    .as_ref()
                    .unwrap()
                    .scene
                    .as_ref()
                    .unwrap()
                    .test_admission_buffers()
            });
            // 不受直接灯照明仍可见；环境与Blend/Mask覆盖不被层规则改写。
            for object in &mut scene.objects {
                object.lighting_layers = CanvasLayerMask::NONE;
            }
            renderer.set_scene(&scene);
            let unlit = f::draw(&mut renderer, &context);
            let mut ambient = scene.clone();
            ambient.lights.clear();
            let mut reference = f::renderer(&context, &ambient, &assets, config);
            let expected = f::draw(&mut reference, &context);
            f::equal(&format!("{label}-none-ambient"), &unlit, &expected);
            assert_ne!(actual.hdr, unlit.hdr, "整数过滤必须实际影响直接光");
            if let Some(before) = spatial_owners {
                assert_eq!(
                    before,
                    renderer
                        .scene
                        .visibility
                        .as_ref()
                        .unwrap()
                        .scene
                        .as_ref()
                        .unwrap()
                        .test_admission_buffers(),
                    "受光变化不能换实际tree/visible/args/catalog"
                );
                assert!(!renderer.diagnostics().spatial.tree_rebuilt);
                assert_eq!(renderer.diagnostics().spatial.uploaded_node_bytes, 0);
            }
            if let Some(before) = initial_depth {
                assert_eq!(
                    before,
                    super::observation::m1(&renderer, &context, &format!("{label}-m1-after")),
                    "纯光照层不能改变M1 actualDepth/HZB"
                );
            }
            if let Some(before) = initial_args {
                assert_eq!(
                    before,
                    super::observation::base_args(
                        &renderer,
                        &context,
                        &format!("{label}-args-after")
                    ),
                    "纯光照层不能改变GPU可见Args"
                );
            }
        }
        unlit(&context);
        super::shadow::verify(&context, attributes);
    }
}

// 同一合同证明unlit和作者发光不由直接光掩码推导；不增加专项或循环。
fn unlit(context: &Arc<GpuContext>) {
    let (mut scene, assets) = f::data();
    for object in &mut scene.objects {
        object.material.inline_surface.unlit = true;
    }
    let config = f::config();
    let mut actual = f::renderer(context, &scene, &assets, config);
    let before = f::draw(&mut actual, context);
    for object in &mut scene.objects {
        object.lighting_layers = CanvasLayerMask::NONE;
    }
    for light in &mut scene.lights {
        light.illumination_mask = CanvasLayerMask::NONE;
    }
    actual.set_scene(&scene);
    let after = f::draw(&mut actual, context);
    let label = format!(
        "e51-unlit-attributes{}",
        actual.scene.instance_buffers.storage_buffers().is_none()
    );
    f::equal(&label, &before, &after);
}
