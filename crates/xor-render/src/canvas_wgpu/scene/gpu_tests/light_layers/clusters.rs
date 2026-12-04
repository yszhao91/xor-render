//! 33/1024真实多word XY∩Z目录，FS整数过滤与逐对象筛灯参考。
use super::{fixture as f, *};

#[test]
#[ignore = "真实GPU：33/1024 Point/Spot多word与Depth候选，完整Light64整数及独立筛灯HDR"]
fn light_layers_forward_plus_words_and_depth_candidates_are_real() {
    let context = f::context(false);
    for count in [33, 1024] {
        let (mut scene, assets) = f::data();
        scene.lights = (0..count)
            .map(|index| {
                let mut light = CanvasSceneLight::new(
                    format!("cluster-{index}"),
                    if index % 2 == 0 {
                        CanvasLightKind::Point
                    } else {
                        CanvasLightKind::Spot
                    },
                );
                light.illumination_mask =
                    CanvasLayerMask::from_bits([0, 1, 1 << 16, 1 << 31, u32::MAX][index % 5]);
                light.shadow_caster_mask = CanvasLayerMask::from_bits(1 << 31);
                light.range = 8.0;
                light.direction = [0.0, 0.0, -1.0];
                light.spot_outer_angle_degrees = 80.0;
                light.position = [
                    (index % 5) as f32 * 0.6 - 1.2,
                    0.0,
                    if index % 7 == 0 { -96.0 } else { 2.0 },
                ];
                light.intensity = 1500.0 / count as f32;
                light.color = [0.4, 0.6, 0.8];
                if index + 1 == count {
                    light.position = [0.0, 0.0, 2.0];
                    light.intensity = 1200.0;
                    light.illumination_mask = CanvasLayerMask::from_bits(1 << 31);
                }
                light
            })
            .collect();
        let mut xy = None;
        for depth in [false, true] {
            let config = ProductionRendererConfig {
                gpu_local_lights: true,
                gpu_local_light_depth: depth,
                ..f::config()
            };
            let mut actual = f::renderer(&context, &scene, &assets, config);
            let image = f::draw(&mut actual, &context);
            let label = format!("e51-cluster-{count}-depth{depth}");
            f::save(&label, &actual, &image);
            let d = actual.diagnostics().local_lighting;
            assert!(d.forward_plus);
            assert_eq!(d.source_local_lights, count as u32);
            assert_eq!(d.depth_clustering, depth);
            assert_eq!(d.compute_dispatches, 1);
            rows(&actual, &context, &scene, &label);
            let view = &actual.scene.local_lighting.views[0];
            assert_eq!(view.plan.words, (count as u32).div_ceil(32));
            let mask = f::words(
                &context,
                &view.mask,
                &format!("{label}-actual-spatial-words"),
            );
            let tail_word = (count - 1) / 32;
            let tail_bit = 1u32 << ((count - 1) % 32);
            assert!(
                mask[..view.plan.z_first_word as usize]
                    .chunks_exact(view.plan.words as usize)
                    .any(|tile| tile[tail_word] & tail_bit != 0),
                "最后源灯必须进入实际XY第二/32个word"
            );
            if depth {
                assert!(mask[view.plan.z_first_word as usize..]
                    .chunks_exact(view.plan.words as usize)
                    .any(|slice| slice[tail_word] & tail_bit != 0));
            }
            for (index, bits) in f::MEMBERS.into_iter().enumerate() {
                let mut filtered = scene.clone();
                filtered
                    .lights
                    .retain(|light| bits & light.illumination_mask.bits() != 0);
                for object in &mut filtered.objects {
                    object.lighting_layers = CanvasLayerMask::ALL;
                }
                let mut reference = f::renderer(&context, &filtered, &assets, config);
                let expected = f::draw(&mut reference, &context);
                f::equal_object(&format!("{label}-object{index}"), &image, &expected, index);
            }
            if let Some(reference) = &xy {
                f::equal(&format!("e51-cluster-{count}-xy-z"), &image, reference);
            } else {
                xy = Some(image);
            }
            if depth {
                let mut removed = scene.clone();
                removed.lights[count - 1].illumination_mask = CanvasLayerMask::NONE;
                actual.set_scene(&removed);
                let changed = f::draw(&mut actual, &context);
                assert_eq!(actual.diagnostics().local_lighting.uploaded_light_bytes, 64);
                assert_ne!(
                    xy.as_ref().unwrap().hdr,
                    changed.hdr,
                    "bit31最后行必须被真实FS消费"
                );
                f::save(&format!("{label}-tail-off"), &actual, &changed);
            }
        }
    }
}
pub(super) fn rows(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) {
    let table = &renderer.scene.local_lighting.table;
    let words = f::words(context, &table.buffer, &format!("{label}-light64"));
    let lights: Vec<_> = scene
        .lights
        .iter()
        .filter(|light| {
            light.kind != CanvasLightKind::Directional && light.enabled && light.intensity > 0.0
        })
        .collect();
    assert_eq!(table.rows.len(), lights.len());
    for (index, light) in lights.into_iter().enumerate() {
        assert_eq!(
            &words[index * 16 + 12..index * 16 + 16],
            &[
                light.illumination_mask.bits(),
                light.shadow_caster_mask.bits(),
                0,
                0
            ],
            "source{index}完整64B整数"
        );
    }
}
