//! 一分配五槽别名、生产参数表扩容重绑与零纹理Copy；含独立纯读寿命。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：五槽同一Texture只收一次，参数表扩容真实rebind不传纹理，0transfer采样guard"]
fn five_slot_aliases_and_parameter_rebind_keep_one_texture_allocation() {
    let (device, queue) = device(false);
    for submit_sample in [false, true] {
        let suffix = if submit_sample { "submit" } else { "cancel" };
        let mut scene = fixtures::scene();
        let textures = &mut scene.objects[0].material.inline_textures;
        textures.base_color = Some("paint".into());
        textures.normal = Some("paint".into());
        textures.metallic_roughness = Some("paint".into());
        textures.occlusion = Some("paint".into());
        textures.emissive = Some("paint".into());
        let assets = fixtures::assets([128, 128, 255, 255], 1, [4, 4], false);
        let mut renderer = make(&device, &scene, &assets, BASELINE + 64);
        let original = draw(&mut renderer, &device, &queue);
        compare(
            &format!("resident-alias-{suffix}-original"),
            &original,
            &scene,
            &assets,
            &device,
            &queue,
        );
        settle(&mut renderer, &device);
        assert_current(&renderer, 64, 5, 5);
        let source = owner(&renderer, "paint");
        let material_buffer = renderer
            .scene
            .instance_buffers
            .material_buffer()
            .unwrap()
            .clone();
        let mut expanded = scene.clone();
        for index in 1..17 {
            let mut object = scene.objects[0].clone();
            object.id = format!("alias-parameters-{index}");
            object.position[0] += index as f32 * 20.0;
            object.material.inline_surface.base_color[0] = 0.3 + index as f32 * 0.02;
            expanded.objects.push(object);
        }
        renderer.set_scene(&expanded);
        let actual = draw(&mut renderer, &device, &queue);
        compare(
            &format!("resident-alias-{suffix}-parameter-growth"),
            &actual,
            &expanded,
            &assets,
            &device,
            &queue,
        );
        assert_ne!(
            renderer.scene.instance_buffers.material_buffer().unwrap(),
            &material_buffer,
            "必须真正扩容参数表触发生产重绑"
        );
        assert!(renderer.diagnostics().material_bind_groups_created > 0);
        assert_eq!(texture_upload_bytes(&renderer), 0);
        let same = owner(&renderer, "paint");
        assert_eq!(same.0, source.0);
        assert!(same.1.same_allocation(&source.1));
        assert_eq!(
            renderer.scene.resident_texture_budget.used_bytes(),
            BASELINE + 64
        );
        assert_current(&renderer, 64, 5, 5);
        let stable = draw(&mut renderer, &device, &queue);
        frame::compare(
            &format!("resident-alias-{suffix}-pure-production"),
            &stable,
            &actual,
        );
        assert_eq!(texture_upload_bytes(&renderer), 0);
        assert_eq!(renderer.diagnostics().material_bind_groups_created, 0);
        drop((source, same, material_buffer));
        sampling::zero_transfer_last_owner(renderer, &device, &queue, submit_sample);
    }
}
