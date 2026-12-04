//! 数据操作不新增UV需求；真实绑定槽的原固定BSDF消费者仍决定原UV资格。
use super::*;
use xor_asset::TextureUvTransform;
const DEFAULT:&str="def material():\n    c = texture_lod(\"base_color\", 1.0)\n    return surface(base_color=vec3(1.0), emissive=c.rgb, roughness=0.25)\n";
const FALLBACK:&str="def material():\n    c = texture_load_checked(\"base_color\", ivec2(0), 0)\n    s = texture_size(\"base_color\")\n    count = texture_levels(\"base_color\")\n    r = 0.25 if c.valid and s.x == u32(1) and s.y == u32(1) and count == u32(1) else 0.75\n    return surface(base_color=vec3(1.0), emissive=c.value.rgb, roughness=r)\n";
const LOAD:&str="def material():\n    c = texture_load_checked(\"base_color\", ivec2(2, 0), 1)\n    s = texture_size(\"base_color\", 1)\n    count = texture_levels(\"base_color\")\n    r = 0.25 if c.valid and s.x == u32(4) and count == u32(4) else 0.75\n    return surface(base_color=vec3(1.0), emissive=c.value.rgb, roughness=r)\n";
#[test]
#[ignore = "真实GPU：默认LOD/绑定Load保原UV1资格，无绑定槽data操作不额外要求UV1"]
fn typed_python_gpu_explicit_mips_separate_uv_and_integer_load_eligibility() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let (mut actual, mut assets) = fixture::input();
        assets.textures.push(fixture::texture(0));
        let mut mesh = assets
            .meshes
            .iter()
            .find(|mesh| mesh.key == "fine")
            .unwrap()
            .clone();
        mesh.key = "mip-uv1".into();
        mesh.uv1 = Some(vec![[0.25, 0.75]; mesh.vertices.len()].into());
        for primitive in &mut mesh.submeshes {
            primitive.uv1_available = true;
        }
        assets.meshes.push(mesh);
        let object = actual.objects[0].clone();
        actual.objects = vec![object.clone(), object.clone(), object];
        for index in 0..3 {
            let key = format!("mip-uv-mode-{index}");
            fixture::add_material(
                &mut assets,
                &key,
                0,
                match index {
                    0 => DEFAULT,
                    1 => LOAD,
                    _ => FALLBACK,
                },
            );
            let material = assets.materials.last_mut().unwrap();
            if index == 2 {
                material.textures.base_color = None;
            }
            material.textures.coordinates.base_color = Some(TextureUvTransform {
                tex_coord: 1,
                offset: [0.5, 0.0],
                ..Default::default()
            });
            assert_eq!(
                material
                    .surface_program()
                    .unwrap()
                    .as_wgsl()
                    .unwrap()
                    .reflection()
                    .default_uv_mask,
                if index == 0 { 1 } else { 0 }
            );
            let object = &mut actual.objects[index];
            object.id = format!("mip-uv-object-{index}");
            object.position = [(index as f32 - 1.0) * 1.1, 0.0, 0.0];
            object.scale = [0.4, 0.65, 1.0];
            object.mesh_asset = Some(if index < 2 { "mip-uv1" } else { "fine" }.into());
            support::bind(object, &key);
        }
        let mut reference = actual.clone();
        fixture::oracle(&mut reference.objects[0], [1.0; 3], 0.25);
        fixture::oracle(&mut reference.objects[1], [1.0, 1.0, 0.0], 0.25);
        fixture::oracle(&mut reference.objects[2], [1.0; 3], 0.25);
        for object in &mut reference.objects {
            object.material.inline_surface.base_color = [1.0; 4];
        }
        let label = format!("typed-python-explicit-mips-uv-attributes{attributes}");
        let mut renderer = fixture::renderer(
            &context,
            &actual,
            &assets,
            MaterialTextureResidencyPolicy::MaxDimension(4),
        );
        let observed = super::super::fixture::draw(
            &mut renderer,
            &context,
            &actual,
            &format!("{label}-actual"),
        );
        let expected = super::super::fixture::reference(
            &context,
            &reference,
            &assets,
            SceneMsaaMode::Disabled,
            &format!("{label}-builtin"),
        );
        capture::equal_surface(&observed, &expected);
        support::visible(&observed, 3);
        assert_eq!(fixture::first(&renderer, "mip-source-0"), 1);
        fact(
            &format!("{label}-facts"),
            serde_json::json!({"attributes":attributes,"first_source_mip":1,"source_extent":[8,4],
            "default_uv1_white":true,"bound_load_uv1_yellow":true,"unbound_data_without_uv1_white":true,"unbound_extent":[1,1],"unbound_levels":1,"visible_ids":3,"diagnostics":renderer.diagnostics()}),
        );
    }
}

#[test]
fn explicit_mip_data_operations_do_not_remove_bound_texture_uv1_guard() {
    let (mut scene, mut assets) = fixture::input();
    assets.textures.push(fixture::texture(0));
    fixture::add_material(&mut assets, "mip-bound-guard", 0, LOAD);
    assets
        .materials
        .last_mut()
        .unwrap()
        .textures
        .coordinates
        .base_color = Some(TextureUvTransform {
        tex_coord: 1,
        ..Default::default()
    });
    support::bind(&mut scene.objects[0], "mip-bound-guard");
    let error = crate::production::validate_render_scene_assets(&scene, &assets).unwrap_err();
    assert!(
        error.to_string().contains("UV1"),
        "原真实bound消费者仍须UV1：{error}"
    );
}
