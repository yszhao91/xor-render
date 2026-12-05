//! 十五槽新操作逐槽加权，按五个真实资源族装配，保持原法线/纹理用途准入。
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
    let mut t = RenderMaterialTextures::default();
    let key = |i| Some(format!("mip-slot-{i}"));
    match group {
        0 => {
            t.base_color = key(0);
            t.normal = key(1);
            t.metallic_roughness = key(2);
            t.occlusion = key(3);
            t.emissive = key(4);
        }
        1 => {
            t.clearcoat = Some(xor_asset::MaterialClearcoatTextures {
                factor: key(5),
                roughness: key(6),
                normal: key(7),
                ..Default::default()
            });
        }
        2 => {
            t.specular = Some(xor_asset::MaterialSpecularTextures {
                factor: key(8),
                color: key(9),
                ..Default::default()
            });
        }
        3 => {
            t.transmission = Some(xor_asset::MaterialTransmissionTextures {
                factor: key(10),
                ..Default::default()
            });
            t.volume = Some(xor_asset::MaterialVolumeTextures {
                thickness: key(11),
                ..Default::default()
            });
        }
        _ => {
            t.anisotropy = Some(xor_asset::MaterialAnisotropyTextures {
                texture: key(12),
                ..Default::default()
            });
            t.sheen = Some(xor_asset::MaterialSheenTextures {
                color: key(13),
                roughness: key(14),
                ..Default::default()
            });
        }
    };
    t
}
pub(super) fn run(context: &Arc<xor_gpu::GpuContext>, attributes: bool, tail: bool) {
    let (mut actual, mut assets) = fixture::input();
    let object = actual.objects[0].clone();
    actual.objects.clear();
    let mut reference = actual.clone();
    for slot in 0..15 {
        let mut texture = fixture::texture(slot % 3);
        texture.key = format!("mip-slot-{slot}");
        texture.srgb = matches!(slot, 0 | 4 | 9 | 13);
        for (level, mip) in texture.mips.iter_mut().enumerate() {
            let pixel = [128, 128, 255, (32 + slot * 11 + level * 5) as u8];
            mip.rgba8 = (0..mip.width * mip.height)
                .flat_map(|_| pixel)
                .collect::<Vec<_>>()
                .into();
        }
        assets.textures.push(texture);
    }
    for (group, slots) in [0..5, 5..8, 8..10, 10..12, 12..15].into_iter().enumerate() {
        let mut source = "def material():\n    value = 0.0\n".to_owned();
        let mut expected = 0.0f32;
        let mut mask = 0u16;
        for slot in slots {
            let weight = (slot + 1) as f32 * 0.125;
            let name = NAMES[slot];
            source.push_str(&format!("    s = texture_size(\"{name}\")\n    n = texture_levels(\"{name}\")\n    a = texture_lod(\"{name}\", vec2(0.125), 1.0)\n    b = texture_load_checked(\"{name}\", ivec2(0), 1)\n    value += (a.a + b.value.a * 0.5 + float(s.x) / 64.0 + float(s.y) / 128.0 + float(n) / 32.0) * {weight}\n    if not b.valid:\n        value += 8.0\n"));
            let (w, h, count) = fixture::SHAPES[slot % 3];
            let alpha = (37 + slot * 11) as f32 / 255.0;
            expected +=
                (alpha + alpha * 0.5 + w as f32 / 64.0 + h as f32 / 128.0 + count as f32 / 32.0)
                    * weight;
            mask |= 1 << slot;
        }
        source.push_str("    return surface(emissive=vec3(value), roughness=0.25)\n");
        let program = support::compiled(&source);
        assert_eq!(program.texture_mask(), mask);
        let surface = crate::production::RenderMaterialSurface {
            normal_scale: 0.0,
            emissive_strength: 1.0,
            ..Default::default()
        };
        let key = format!("mip-family-{group}");
        assets.materials.push(support::material(
            &key,
            surface.clone(),
            textures(group),
            program,
        ));
        let mut a = object.clone();
        a.id = format!("mip-family-object-{group}");
        a.position = [(group as f32 - 2.0) * 0.7, 0.0, 0.0];
        a.scale = [0.26, 0.65, 1.0];
        support::bind(&mut a, &key);
        let mut b = a.clone();
        fixture::oracle(&mut b, [expected; 3], 0.25);
        b.material.inline_surface.normal_scale = 0.0;
        if group == 0 {
            b.material.inline_textures.normal = Some("mip-slot-1".into());
        }
        actual.objects.push(a);
        reference.objects.push(b);
    }
    let label = format!("typed-python-explicit-mips-families-attributes{attributes}-tail{tail}");
    let policy = if tail {
        MaterialTextureResidencyPolicy::MaxDimension(4)
    } else {
        MaterialTextureResidencyPolicy::Full
    };
    let mut renderer = fixture::renderer(context, &actual, &assets, policy);
    let observed =
        super::super::fixture::draw(&mut renderer, context, &actual, &format!("{label}-actual"));
    let expected = super::super::fixture::reference(
        context,
        &reference,
        &assets,
        SceneMsaaMode::Disabled,
        &format!("{label}-builtin"),
    );
    capture::equal_surface(&observed, &expected);
    support::visible(&observed, 5);
    let firsts = (0..15)
        .map(|slot| fixture::first(&renderer, &format!("mip-slot-{slot}")))
        .collect::<Vec<_>>();
    assert_eq!(firsts, vec![u32::from(tail); 15]);
    fact(
        &format!("{label}-facts"),
        serde_json::json!({"attributes":attributes,"tail":tail,"slots":15,"resource_families":5,"srgb_slots":[0,4,9,13],
        "first_source_mips":firsts,"source_shapes":(0..15).map(|i|fixture::SHAPES[i%3]).collect::<Vec<_>>(),"visible_ids":5,"diagnostics":renderer.diagnostics()}),
    );
}
