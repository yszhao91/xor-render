//! 对照作者单层真实上传，不从actual descriptor/plan复制答案。
use super::{fixture as f, *};
#[test]
#[ignore = "实际GPU：五槽sampler寻址/六过滤、source0独立严格参考与min/mag区分"]
fn production_slot_samplers_preserve_source_zero_and_distinct_min_mag() {
    let context = super::super::scene_msaa::fixture::context();
    let (mut scene, assets) = f::data();
    for (ordinal, codes) in [
        [
            [0, 1, 1, 0],
            [1, 2, 0, 1],
            [2, 0, 0, 2],
            [0, 2, 1, 3],
            [2, 1, 0, 4],
        ],
        [
            [2, 1, 0, 1],
            [0, 2, 1, 0],
            [1, 0, 1, 3],
            [2, 2, 0, 4],
            [1, 1, 1, 5],
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let descriptors = codes.map(|c| TextureSamplerDescriptor::from_codes(c).unwrap());
        scene.objects[0].material.inline_textures.samplers =
            MaterialTextureSamplers::from_slots(descriptors.map(Some));
        let mut actual = f::renderer(&context, &scene, &assets);
        let current = f::draw(&mut actual, &context, &scene);
        let cache = actual.scene.materials.as_ref().unwrap();
        let samplers = cache.test_material_samplers(&actual.scene.mesh.batches[0].material_key);
        let owners = cache.test_sampling_owners();
        assert_eq!(owners.len(), 1);
        assert_eq!(owners[0].0.size(), 288);
        assert_eq!(owners[0].1.bytes(), 288);
        // 独立作者参考：无mip槽真的仅上传作者level0，sampler使用对应有mip过滤。
        let mut authored = assets.clone();
        let mut reference_scene = scene.clone();
        let references = core::array::from_fn(|slot| {
            let mut d = descriptors[slot];
            if !d.uses_mipmaps() {
                authored.textures[slot].mips.truncate(1);
                d.min_filter = match d.min_filter {
                    TextureMinFilter::Nearest => TextureMinFilter::NearestMipmapNearest,
                    TextureMinFilter::Linear => TextureMinFilter::LinearMipmapNearest,
                    _ => unreachable!(),
                };
            }
            Some(d)
        });
        reference_scene.objects[0].material.inline_textures.samplers =
            MaterialTextureSamplers::from_slots(references);
        let mut reference = f::renderer(&context, &reference_scene, &authored);
        let expected = f::draw(&mut reference, &context, &reference_scene);
        f::equal(
            &format!("e63-sampler-source0-{ordinal}"),
            &current,
            &expected,
        );
        let old_groups = cache.test_bindings_with_resources();
        let stable = f::draw(&mut actual, &context, &scene);
        f::equal(&format!("e63-sampler-stable-{ordinal}"), &stable, &current);
        let new_groups = actual
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_bindings_with_resources();
        assert_eq!(
            samplers,
            actual
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_material_samplers(&actual.scene.mesh.batches[0].material_key)
        );
        assert_eq!(old_groups[0].0, new_groups[0].0, "稳定帧不重建BG或sampler");
        // 强缩小下反证maxLod=0误用mag：改成min=mag的独立渲染必须不同。
        let mut wrong_scene = scene.clone();
        let mut wrong = descriptors;
        for d in &mut wrong {
            if !d.uses_mipmaps() {
                d.min_filter = match d.mag_filter {
                    TextureMagFilter::Nearest => TextureMinFilter::Nearest,
                    TextureMagFilter::Linear => TextureMinFilter::Linear,
                };
            }
        }
        wrong_scene.objects[0].material.inline_textures.samplers =
            MaterialTextureSamplers::from_slots(wrong.map(Some));
        let mut wrong = f::renderer(&context, &wrong_scene, &assets);
        assert_ne!(
            f::draw(&mut wrong, &context, &wrong_scene).hdr,
            current.hdr,
            "真实强缩小必须使用min，不能被相同min/mag掩盖"
        );
    }
}
