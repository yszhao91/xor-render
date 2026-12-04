//! 真实Main/ARM/Normal消费同fine材质位置，Depth必须仍为实际GeoMip几何。
use super::*;
#[test]
#[ignore = "真实GPU：LOD3细三角海拔权重/三平面坐标及144B变换、实际深度保持"]
fn terrain_fine_position_actual_lod_height_weights_and_triplanar_coordinates() {
    let context = super::super::shared_surface::fixture::context(false);
    for pattern in [false, true] {
        let (mut scene, assets) = fine_position_fixture::input(pattern);
        // 每个fine顶点精确落在整数屏幕格，避免细/粗三角分别亚像素量化而改变UV。
        // 保留原相机；任意Euler/镜像/非均匀TRS另由生产WGSL Compute强参照校验。
        scene.objects[0].position[1] = 0.04;
        scene.objects[0].rotation_degrees[1] = 0.;
        scene.objects[0].scale = [-1.125, 1.75, 1.125];
        let views = fixture::views();
        let mut actual = f::renderer(&context, &scene, &assets, fixture::config(true), false);
        let mut exact = f::renderer(&context, &scene, &assets, fixture::config(false), false);
        let a = capture::submit(
            capture::encode(&mut actual, &context, &views).unwrap(),
            &context,
            &format!("terrain-fine-position-coarse-{pattern}"),
        );
        let b = capture::submit(
            capture::encode(&mut exact, &context, &views).unwrap(),
            &context,
            &format!("terrain-fine-position-reference-{pattern}"),
        );
        observation::levels(
            &actual,
            &context,
            &format!("terrain-fine-position-levels-{pattern}"),
            [3; 4],
        );
        eprintln!(
            "细材质实际GPU图像case={}：整数屏幕格同UV参照",
            if pattern {
                "三平面checker"
            } else {
                "海拔过渡"
            }
        );
        fine_normals::equal_shading(&a, &b);
        let mut geometry_diff = 0;
        let mut variation = std::collections::HashSet::new();
        for i in 0..64 * 32 {
            if a.depth(i) <= 0. || b.depth(i) <= 0. {
                continue;
            }
            geometry_diff += usize::from(a.depth(i).to_bits() != b.depth(i).to_bits());
            variation.insert([a.rgba[i * 4], a.rgba[i * 4 + 1], a.rgba[i * 4 + 2]]);
            let roughness = |v: &capture::Capture| {
                half::f16::from_bits(u16::from_le_bytes(
                    v.raw[1][i * 8 + 6..i * 8 + 8].try_into().unwrap(),
                ))
                .to_f32()
            };
            assert!(
                (roughness(&a) - roughness(&b)).abs() <= 0.002,
                "ARM海拔权重与纹理坐标不能随粗LOD变化：case={pattern} pixel=({},{}) coarse={} fine={}",
                i % 64,
                i / 64,
                roughness(&a),
                roughness(&b)
            );
        }
        assert!(
            geometry_diff > 25,
            "细材质不得把实际GeoMip深度偷换成fine几何"
        );
        assert!(
            variation.len() > 8,
            "必须覆盖真实海拔/纹理变化，不能恒色假通过"
        );
        if !pattern {
            // 任意Rx/Ry/Rz、镜像与非均匀缩放由同真实资源owner交给生产Shader探针。
            scene.objects[0].rotation_degrees = [13., 27., -8.];
            scene.objects[0].scale = [-2., 3., 4.];
            scene.objects[0].position = [20., -3., 5.];
            actual.set_scene(&scene);
            let frame = capture::encode(&mut actual, &context, &views).unwrap();
            capture::submit(frame, &context, "terrain-fine-position-general-trs");
            fine_position_probe::verify(&actual, &context, &scene.objects[0], &assets);
        }
    }
}
