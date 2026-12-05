//! 十五槽拆入实际基础/涂层/高光/玻璃/纤维族，避免创建一个超设备完整族冒充支持。
use super::*;

const NAMES: [&str; 15] = [
    "base_color",
    "normal",
    "metallic_roughness",
    "occlusion",
    "emissive",
    "clearcoat_factor",
    "clearcoat_roughness",
    "clearcoat_normal",
    "specular_factor",
    "specular_color",
    "transmission",
    "volume_thickness",
    "anisotropy",
    "sheen_color",
    "sheen_roughness",
];

fn textures(group: usize) -> RenderMaterialTextures {
    let mut result = RenderMaterialTextures::default();
    let name = |i| Some(format!("typed-slot-{i}"));
    match group {
        0 => {
            result.base_color = name(0);
            result.normal = name(1);
            result.metallic_roughness = name(2);
            result.occlusion = name(3);
            result.emissive = name(4);
        }
        1 => {
            result.clearcoat = Some(xor_asset::MaterialClearcoatTextures {
                factor: name(5),
                roughness: name(6),
                normal: name(7),
                ..Default::default()
            })
        }
        2 => {
            result.specular = Some(xor_asset::MaterialSpecularTextures {
                factor: name(8),
                color: name(9),
                ..Default::default()
            })
        }
        3 => {
            result.transmission = Some(xor_asset::MaterialTransmissionTextures {
                factor: name(10),
                ..Default::default()
            });
            result.volume = Some(xor_asset::MaterialVolumeTextures {
                thickness: name(11),
                ..Default::default()
            });
        }
        _ => {
            result.anisotropy = Some(xor_asset::MaterialAnisotropyTextures {
                texture: name(12),
                ..Default::default()
            });
            result.sheen = Some(xor_asset::MaterialSheenTextures {
                color: name(13),
                roughness: name(14),
                ..Default::default()
            });
        }
    }
    result
}

#[test]
#[ignore = "实际GPU：Python十五槽全部采样及五实际资源族/双消费者独立oracle"]
fn typed_python_gpu_all_fifteen_slots_use_actual_resource_families() {
    let context = base::context(false);
    let (mut actual, mut reference, mut assets) = fixture::sources(0.25, [1.0; 3]);
    let original = actual.objects[0].clone();
    actual.objects.clear();
    reference.objects.clear();
    for i in 0..15 {
        // Alpha不受sRGB解码影响；15个不同非零值使错误槽/零类型桩/白fallback产生不同结果。
        assets.textures.push(support::texture(
            &format!("typed-slot-{i}"),
            matches!(i, 0 | 4 | 9 | 13),
            1,
            vec![128, 128, 255, (32 + i * 11) as u8],
        ));
    }
    for (group, slots) in [0..5, 5..8, 8..10, 10..12, 12..15].into_iter().enumerate() {
        let mut source = "def material():\n    value = 0.0\n".to_string();
        let mut expected = 0.0f32;
        let mut mask = 0u16;
        for i in slots {
            let weight = (i + 1) as f32 * 0.125;
            source.push_str(&format!(
                "    value += texture(\"{}\").a * {weight}\n",
                NAMES[i]
            ));
            expected += (32 + i * 11) as f32 / 255.0 * weight;
            mask |= 1 << i;
        }
        source.push_str("    return surface(emissive=vec3(value), roughness=0.25)\n");
        let program = support::compiled(&source);
        assert_eq!(program.texture_mask(), mask);
        let surface = crate::production::RenderMaterialSurface {
            normal_scale: 0.0,
            roughness: 0.8,
            emissive_color: [0.125; 3],
            emissive_strength: 1.0,
            ..Default::default()
        };
        let key = format!("typed-slot-family-{group}");
        assets.materials.push(support::material(
            &key,
            surface.clone(),
            textures(group),
            program,
        ));
        let mut a = original.clone();
        a.id = format!("typed-slot-object-{group}");
        a.position = [(group as f32 - 2.0) * 0.7, 0.0, 0.0];
        a.scale = [0.26, 0.65, 1.0];
        support::bind(&mut a, &key);
        let mut b = a.clone();
        b.material.use_inline = true;
        b.material.slots.clear();
        b.material.inline_graph = None;
        b.material.inline_textures = Default::default();
        // 本项验证十五槽采样及roughness；两侧使用同一个原normal资格/纹理/scale。
        // 不能一侧强连世界法线、另一侧移除normal图，再要求不同运算路径的零符号相同。
        if group == 0 {
            b.material.inline_textures.normal = Some("typed-slot-1".into());
        }
        b.material.inline_surface = surface;
        b.material.inline_surface.roughness = 0.25;
        b.material.inline_surface.emissive_color = [expected; 3];
        actual.objects.push(a);
        reference.objects.push(b);
    }
    let samples = SceneMsaaMode::Disabled;
    let mut renderer = fixture::renderer(&context, 0, samples, 192, &actual, &assets);
    let observed = fixture::draw(
        &mut renderer,
        &context,
        &actual,
        "typed-python-fifteen-slots-five-families",
    );
    let expected = fixture::reference(
        &context,
        &reference,
        &assets,
        samples,
        "typed-python-fifteen-slots-builtin",
    );
    capture::equal_surface(&observed, &expected);
    support::visible(&observed, 5);
    assert_eq!(
        renderer
            .scene
            .mesh
            .author_programs
            .as_ref()
            .map(|p| &p.directory)
            .unwrap()
            .programs()
            .len(),
        5
    );
}
