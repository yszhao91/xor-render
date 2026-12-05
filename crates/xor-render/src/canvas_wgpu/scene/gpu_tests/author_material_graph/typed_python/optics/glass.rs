//! 真实折射用倾斜有限厚度面与有色几何背景；factor0隔离IOR方向/LOD，防仅测Fresnel。
use super::*;
use crate::canvas_wgpu::scene::gpu_tests::glass_transmission::fixture as original_glass;
#[test]
#[ignore = "真实GPU：三前端有效IOR同时到真实Glass折射/LOD，0/1/1.33/最大有限值"]
fn typed_python_gpu_optics_ior_reaches_real_glass_and_finite_extremes() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let (original, mut assets) = original_glass::data();
        let mut front = original.objects[0].clone();
        front.rotation_degrees = [0.0, 25.0, 0.0];
        front.scale = [0.9, 0.9, 1.0];
        front.material.inline_surface.roughness = 0.35;
        front.material.inline_surface.volume = Some(xor_asset::VolumeParameters {
            thickness: 0.5,
            ..Default::default()
        });
        let raw = front.material.inline_surface.clone();
        let background = original.objects[1].clone();
        let mut scene = original.clone();
        scene.objects = vec![front];
        for index in 0..6 {
            let mut object = background.clone();
            object.id = format!("optics-background-{index}");
            object.position = [index as f32 * 0.6 - 1.5, 0.0, -1.0];
            object.scale = [0.3, 1.3, 1.0];
            object.material.inline_surface.base_color = [
                if index % 3 == 0 { 1.0 } else { 0.125 },
                if index % 3 == 1 { 1.0 } else { 0.125 },
                if index % 3 == 2 { 1.0 } else { 0.125 },
                1.0,
            ];
            scene.objects.push(object);
        }
        let mut normal_incidence = None;
        for (index, ior) in [0.0, 1.0, 1.33, f32::MAX].into_iter().enumerate() {
            let key = format!("optics-glass-{index}");
            let case = cases::Case {
                mask: 5,
                valid: 5,
                raw: 1,
                language: index % 3,
                raw_read: false,
                values: cases::Values {
                    factor: 0.0,
                    color: [1.0; 3],
                    ior,
                },
            };
            assets.materials.push(support::material(
                &key,
                raw.clone(),
                Default::default(),
                programs::compiled(case),
            ));
            let mut actual = scene.clone();
            support::bind(&mut actual.objects[0], &key);
            let mut reference = scene.clone();
            reference.objects[0].material.inline_surface.ior = Some(ior);
            reference.objects[0].material.inline_surface.specular =
                Some(xor_asset::SpecularParameters {
                    factor: 0.0,
                    color: [1.0; 3],
                });
            let label = format!("typed-python-optics-glass-attributes{attributes}-case{index}");
            let mut renderer = fixture::renderer(&context, &actual, &assets);
            let observed =
                fixture::draw(&mut renderer, &context, &actual, &format!("{label}-actual"));
            let mut builtin = fixture::renderer(&context, &reference, &assets);
            let expected = fixture::draw(
                &mut builtin,
                &context,
                &reference,
                &format!("{label}-builtin"),
            );
            capture::equal_surface(&observed, &expected);
            support::visible(&observed, 7);
            assert_eq!(renderer.scene.mesh.glass.len(), 1);
            assert!(renderer
                .diagnostics()
                .passes
                .contains(&crate::production::ProductionPass::GlassForward));
            if index == 1 {
                normal_incidence = Some(observed.hdr.clone());
            }
            if index == 2 {
                assert_ne!(
                    observed.hdr.as_slice(),
                    normal_incidence.as_ref().unwrap().as_slice(),
                    "factor0保持相同能量，倾斜有限厚度几何的IOR必须实际改变折射方向/LOD"
                );
            }
            fact(
                &format!("{label}-facts"),
                serde_json::json!({"attributes":attributes,"ior":ior,
                "ior_bits":ior.to_bits(),"frontend":(["graph","python","native"][case.language]),
                "factor":0.0,"front_rotation_degrees":[0.0,25.0,0.0],"thickness":0.5,
                "visible_ids":7,"actual_glass_batches":renderer.scene.mesh.glass.len(),
                "diagnostics":renderer.diagnostics(),"oracle":"同倾斜网格/彩条opaque背景的内建有效IOR；0factor隔离IOR方向/LOD"}),
            );
        }
    }
}
