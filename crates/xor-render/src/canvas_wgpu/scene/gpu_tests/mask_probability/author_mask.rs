//! 作者半面遮罩与真正只保留右半几何的独立参考，使用同一相机和实际投影绘制。
use super::fixture;
use crate::production::{RenderAlphaMode, RenderMaterialAsset};

#[test]
#[ignore = "真实GPU：Python遮罩和几何裁半逐像素比较主图、深度、ID、运动与方向投影"]
fn python_hard_mask_matches_clipped_mesh_across_camera_and_light_views() {
    let context = super::super::shared_surface::fixture::context(false);
    let (mut scene, mut assets) = fixture::source(255);
    let object = &mut scene.objects[0];
    object.material.inline_textures = Default::default();
    object.material.inline_surface.mask_coverage = xor_asset::MaterialMaskCoverage::HardCutoff;
    object.material.inline_surface.alpha_mode = RenderAlphaMode::Opaque;
    assets.textures.clear();
    let mut reference_assets = assets.clone();
    let mesh = &mut reference_assets.meshes[0];
    // 保留原四角顶点及总Bounds；用两枚边中点和新索引独立构造右半四边形。
    let mut vertices = mesh.vertices.to_vec();
    for corner in [0, 3] {
        let mut midpoint = vertices[corner];
        midpoint.position[0] = 0.0;
        midpoint.uv[0] = 0.5;
        vertices.push(midpoint);
    }
    mesh.vertices = vertices.into();
    mesh.indices = vec![4, 1, 2, 4, 2, 5].into();
    let mut reference = fixture::renderer(&context, &scene, &reference_assets, 0);
    fixture::draw(&mut reference, &context, &scene, "geometry-mask-warm");
    let expected = fixture::draw(&mut reference, &context, &scene, "geometry-mask");
    let shadow =
        |r: &_| super::super::mirrored_reference::shadow(r, context.device(), context.queue());
    let expected_shadow = shadow(&reference);

    let object = &mut scene.objects[0];
    let mut surface = object.material.inline_surface.clone();
    surface.alpha_mode = RenderAlphaMode::Mask;
    surface.alpha_cutoff = 0.5;
    surface.base_color[3] = 0.0;
    let python = xor_xsl::compile_xsl(
        "def material():\n    return surface()\n\ndef material_mask():\n    return uv().x\n",
        "half-panel.xsl",
    )
    .unwrap();
    let native = xor_xsl::native_wgsl::compile(
        "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{return XorSurface();}\nfn material_mask(uv:vec2<f32>)->f32{return uv.x;}",
        "half-panel.wgsl",
        &Default::default(),
    ).unwrap();
    assets.materials.push(RenderMaterialAsset {
        key: "half-panel".into(),
        label: "half-panel".into(),
        revision: 1,
        surface,
        textures: Default::default(),
        named_parameters: Default::default(),
        program: None,
    });
    object.material.use_inline = false;
    object.material.slots = vec!["half-panel".into()];
    for (route, program) in [
        (0, python),
        (
            2,
            std::sync::Arc::new(xor_asset::CompiledMaterialProgram::Wgsl(native)),
        ),
    ] {
        assets.materials.last_mut().unwrap().program =
            Some(xor_asset::ReadyMaterialProgram::from_surface(program));
        let mut renderer = fixture::renderer(&context, &scene, &assets, route);
        fixture::draw(
            &mut renderer,
            &context,
            &scene,
            &format!("author-mask-{route}-warm"),
        );
        let actual = fixture::draw(
            &mut renderer,
            &context,
            &scene,
            &format!("author-mask-{route}"),
        );
        // 参考必须既有存活片元，也有可点穿的孔洞。
        let card = actual
            .lookup
            .iter()
            .position(|s| s == "area-probability")
            .unwrap() as u32;
        let kept = fixture::pixels().filter(|i| actual.id(*i) == card).count();
        assert!(kept > 400 && fixture::pixels().count() - kept > 400);
        assert_eq!(actual.lookup, expected.lookup);
        for (label, a, b) in [
            ("颜色", &actual.rgba, &expected.rgba),
            ("HDR", &actual.hdr, &expected.hdr),
            ("深度", &actual.raw[0], &expected.raw[0]),
            ("法线粗糙度", &actual.raw[1], &expected.raw[1]),
            ("对象ID", &actual.raw[2], &expected.raw[2]),
            ("运动", &actual.raw[3], &expected.raw[3]),
        ] {
            assert_eq!(a.len(), b.len());
            assert_eq!(
                a.iter().zip(b).position(|(x, y)| x != y),
                None,
                "路由{route}的{label}存在错误字节"
            );
        }
        let projected = shadow(&renderer);
        assert_eq!(projected.len(), expected_shadow.len());
        let mut occupied = 0;
        for (sample, reference) in projected
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected_shadow.as_chunks::<4>().0)
        {
            let (sample, reference) = (f32::from_le_bytes(*sample), f32::from_le_bytes(*reference));
            assert_eq!(sample < 1.0, reference < 1.0, "投影孔洞必须与真实半面一致");
            assert!((sample - reference).abs() < 0.00001);
            occupied += usize::from(reference < 1.0);
        }
        assert!(occupied > 100, "方向阴影必须写入有效深度");
        eprintln!(
            "作者遮罩 route={route} 相机前景={kept}/{} 方向投影={occupied}/{}",
            fixture::pixels().count(),
            projected.len() / 4
        );
    }
}
