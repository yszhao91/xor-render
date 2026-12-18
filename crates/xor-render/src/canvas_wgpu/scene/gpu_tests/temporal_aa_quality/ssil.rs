//! 同一真实 HDR 帧中对照原色和候选，避免曝光、屏摄或色调曲线干扰。
use super::*;

#[test]
#[ignore = "真实GPU：斜墙换色、首帧反射、共面负控与CAD隔离"]
fn temporal_aa_ssil_reflects_facing_wall_only_inside_game_view() {
    let context = fixture::context();
    let requests = fixture::requests(1, true);
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        for (channel, tilt) in [(0, -60.0), (2, -60.0), (0, 0.0)] {
            let (mut scene, assets) = geometry::data(false);
            scene.objects.truncate(1);
            let plane = &mut scene.objects[0];
            plane.layers = CanvasLayerMask::from_bits(3);
            plane.material.inline_textures = Default::default();
            plane.material.inline_surface = RenderMaterialSurface {
                base_color: [0.5, 0.5, 0.5, 1.],
                roughness: 0.8,
                emissive_strength: 0.2,
                ..Default::default()
            };
            plane.position = [0.; 3];
            let mut wall = plane.clone();
            wall.id = "reflecting-wall".into();
            wall.material.inline_surface.unlit = true;
            wall.material.inline_surface.emissive_strength = 0.;
            let mut color = [0., 0., 0., 1.];
            color[channel] = 1.;
            wall.material.inline_surface.base_color = color;
            // 左边缘与底面相接；平行负控即使有色差也不能产生反射。
            wall.rotation_degrees[1] = tilt;
            wall.scale[0] = 0.5;
            wall.position = [0.25, 0., if tilt == 0. { 0.01 } else { 0.433013 }];
            scene.objects.push(wall);
            let mut renderer =
                fixture::renderer_mode(&context, &scene, &assets, samples, TemporalAaMode::TaaSsil);
            let label = format!("ssil-{samples:?}-{channel}-{tilt}");
            let frame = capture::draw(&mut renderer, &context, EXTENT, &requests, &label);
            oracle::finite(&frame.candidate);
            let current = oracle::pixels(&frame.current);
            let result = oracle::pixels(&frame.candidate);
            let mut changed = 0;
            for (i, (a, b)) in current.iter().zip(&result).enumerate() {
                let x = i % 96;
                let y = i / 96;
                if x >= 48 || tilt == 0. {
                    assert_eq!(a, b, "{label} CAD或共面 {x},{y}");
                } else if (14..22).contains(&x) && (10..38).contains(&y) {
                    assert_eq!(a[2 - channel], b[2 - channel], "{label} 异色串扰");
                    changed += usize::from(b[channel] > a[channel] + 0.00001);
                }
            }
            eprintln!("{label} changed={changed}/224");
            if tilt != 0. {
                assert!(changed > 60, "{label} {changed}");
            }
        }
    }
}
