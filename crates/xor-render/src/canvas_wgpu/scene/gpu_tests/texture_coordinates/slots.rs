//! 每槽有实际主图消费者；参考将同作者变换烘到独立UV0，保留真实纹理和PSO。
use super::*;
#[test]
#[ignore = "实际GPU：UV0/1五槽独立Grad、Storage/Attributes与Mask阴影作者参考"]
fn production_uv_sets_and_slot_transforms_match_independent_authored_coordinates() {
    for attributes in [false, true] {
        let context = super::super::data_layers::fixture::context(attributes);
        for slot in 0..5 {
            let (mut scene, assets) = data::data();
            data::only_slot(&mut scene, slot);
            let uv = xor_asset::TextureUvTransform {
                tex_coord: 1,
                offset: [0.25, 0.125],
                rotation: 0.,
                scale: [2., 0.5],
            };
            let mut slots = [None; 5];
            slots[slot] = Some(uv);
            scene.objects[0].material.inline_textures.coordinates =
                xor_asset::MaterialTextureCoordinates::from_slots(slots);
            let mut actual = data::renderer(&context, &scene, &assets);
            let current = f::draw(&mut actual, &context, &scene);
            let mut authored = assets.clone();
            data::bake_uv(&mut authored.meshes[0], uv);
            if slot == 1 {
                // UV1是手写mirrorU，正scale保留T=-X/B=Y；参考来自独立几何框架。
                let vertices = authored.meshes[0]
                    .vertices
                    .iter()
                    .map(|v| RenderMeshVertex {
                        tangent: [-1., 0., 0., -1.],
                        ..*v
                    })
                    .collect::<Vec<_>>();
                authored.meshes[0].vertices = vertices.into();
            }
            let mut reference_scene = scene.clone();
            reference_scene.objects[0]
                .material
                .inline_textures
                .coordinates = Default::default();
            let mut reference = data::renderer(&context, &reference_scene, &authored);
            let expected = f::draw(&mut reference, &context, &reference_scene);
            let label = format!("e64-slot{slot}-attributes{attributes}");
            f::equal(&label, &current, &expected);
            if slot == 1 && !attributes {
                // 一个代表槽穿过真实v6材料bank/UV1bank，再回到同生产渲染入口。
                let mut packaged_assets = assets.clone();
                packaged_assets.materials.push(RenderMaterialAsset {
                    named_parameters: Default::default(),
                    program: None,
                    key: "e64-runtime-material".into(),
                    revision: 1,
                    label: "运行包UV1法线".into(),
                    surface: scene.objects[0].material.inline_surface.clone(),
                    textures: scene.objects[0].material.inline_textures.clone(),
                });
                let options = RuntimeRenderOptions::new(f::config()).unwrap();
                let package = encode_render_asset_package(
                    &packaged_assets,
                    &options,
                    RenderAssetPackageLimits::default(),
                )
                .unwrap();
                super::super::image::save("e64-v6-consumer", "metadata", package.metadata());
                super::super::image::save("e64-v6-consumer", "payload", package.payload());
                let loaded = decode_render_asset_package(
                    package.metadata(),
                    package.payload(),
                    RenderAssetPackageLimits::default(),
                )
                .unwrap();
                let mut packaged_scene = scene.clone();
                packaged_scene.objects[0].material.slots = vec!["e64-runtime-material".into()];
                let mut consumer = super::super::data_layers::fixture::renderer(
                    &context,
                    &packaged_scene,
                    &loaded.assets,
                    loaded.options.renderer_config(),
                );
                let decoded = f::draw(&mut consumer, &context, &packaged_scene);
                f::equal("e64-v6-consumer-direct", &decoded, &current);
                f::equal("e64-v6-consumer-authored", &decoded, &expected);
            }
            let actual_words = words::read(&actual, &context, &format!("{label}-sampling208"));
            // 独立手算所有52word；不是从GPU布局/生产key重建参考。
            let mut expected_words = [0u32; 52];
            expected_words[..10].fill(1f32.to_bits());
            for index in 0..5 {
                expected_words[12 + index * 8] = 1f32.to_bits();
                expected_words[17 + index * 8] = 1f32.to_bits();
            }
            expected_words[12 + slot * 8..20 + slot * 8].copy_from_slice(&[
                2f32.to_bits(),
                0,
                0.25f32.to_bits(),
                1,
                0,
                0.5f32.to_bits(),
                0.125f32.to_bits(),
                u32::from(slot == 1),
            ]);
            assert_eq!(
                actual_words, expected_words,
                "完整实际208B保留驻留尺度/每槽矩阵/框架整数"
            );
            let cache = actual.scene.materials.as_ref().unwrap();
            assert_eq!(cache.test_sampling_owners()[0].0.size(), 288);
            assert_eq!(
                std::mem::size_of::<super::super::super::mesh::SceneVertex>(),
                72
            );
            if slot == 0 {
                let a = super::super::geometry_paging::shadow_probe::read_with_coverage(
                    &actual,
                    &context,
                    &format!("{label}-shadow-actual"),
                    true,
                );
                let b = super::super::geometry_paging::shadow_probe::read_with_coverage(
                    &reference,
                    &context,
                    &format!("{label}-shadow-reference"),
                    true,
                );
                assert_eq!(a, b, "实际Mask阴影必须使用同base槽UV/Grad");
            }
        }
    }
}
