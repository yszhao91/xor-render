//! 同程序多实例按真实TRS/双面/Alpha补槽，既有Direct及其它程序不能被重建。
use super::*;
use crate::production::RenderAlphaMode;
fn facts(values: &[measure::Owner]) -> serde_json::Value {
    serde_json::json!(values.iter().map(|v|serde_json::json!({"domain":v.domain,"family":v.family,
        "raster":v.raster,"role":v.role,"selected":v.selected,"owner":format!("{:x}",v.identity),"pipelines":v.pipelines})).collect::<Vec<_>>())
}
fn same(a: &measure::Owner, b: &measure::Owner) -> bool {
    (a.domain, a.family, a.raster, a.role, &a.selected)
        == (b.domain, b.family, b.raster, b.role, &b.selected)
}
#[test]
#[ignore = "实际GPU：正负手性/双面增量及同program Opaque+Blend，旧帧与无关Owner不重编"]
fn typed_python_gpu_capacity_raster_roles_only_extend_actual_program_state() {
    for attributes in [false, true] {
        run(attributes);
    }
}
fn run(attributes: bool) {
    let context = base::context(attributes);
    let f = fixture::input(16, false);
    let label = format!("typed-python-capacity-raster-attributes{attributes}");
    let mut actual = f.actual.clone();
    let mut oracle = f.reference.clone();
    let mut assets = f.assets.clone();
    let program = f.programs[1].value.digest();
    let mut material = assets.materials[1].clone();
    material.key = "raster-shared-x".into();
    let material_index = assets.materials.len();
    assets.materials.push(material);
    let mut extra = actual.objects[1].clone();
    extra.id = "raster-shared-x".into();
    extra.position = [-2.17, 0.45, 0.0];
    support::bind(&mut extra, "raster-shared-x");
    actual.objects.push(extra);
    let mut extra = oracle.objects[1].clone();
    extra.id = "raster-shared-x".into();
    extra.position = [-2.17, 0.45, 0.0];
    oracle.objects.push(extra);
    let mut renderer = fixture::renderer(&context, &f);
    renderer.set_assets(&assets);
    renderer.set_scene(&actual);
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let image = capture::submit(
        life_support::pending(&mut renderer, &context, &actual, true),
        &context,
        &format!("{label}-stage0"),
    );
    let mut expected =
        life_support::reference(&context, &f, &oracle, true, &format!("{label}-builtin0"));
    capture::equal_surface(&image, &expected);
    support::visible(&image, 17);
    let mut records = Vec::new();
    for stage in 1..=3 {
        let before = measure::owners(&renderer);
        crate::canvas_wgpu::scene::program_preparation::test_observation::marker(|| {
            serde_json::json!({
            "label":"raster-held-before","attributes":attributes,"stage":stage,
            "scene_programs":renderer.diagnostics().scene_programs,"author_live":counter.live()})
        });
        let held = life_support::pending(&mut renderer, &context, &actual, true);
        crate::canvas_wgpu::scene::program_preparation::test_observation::marker(|| {
            serde_json::json!({
            "label":"raster-held-after","attributes":attributes,"stage":stage,
            "scene_programs":renderer.diagnostics().scene_programs,"author_live":counter.live()})
        });
        if stage == 1 {
            actual.objects[16].scale[0] *= -1.0;
            oracle.objects[16].scale[0] *= -1.0;
        }
        if stage == 2 {
            // 保已激活的slot1实例，再补slot3；所有旧选择都有真实当前consumer。
            let mut old_material = assets.materials[material_index].clone();
            old_material.key = "raster-shared-y".into();
            assets.materials.push(old_material);
            let mut y = actual.objects[16].clone();
            y.id = "raster-shared-y".into();
            y.position[0] = -1.55;
            support::bind(&mut y, "raster-shared-y");
            actual.objects.push(y);
            let mut y = oracle.objects[16].clone();
            y.id = "raster-shared-y".into();
            y.position[0] = -1.55;
            oracle.objects.push(y);
            assets.materials[material_index].surface.double_sided = true;
            oracle.objects[16].material.inline_surface.double_sided = true;
            let mut material = assets.materials[material_index].clone();
            material.key = "raster-shared-z".into();
            assets.materials.push(material);
            let mut z = actual.objects[16].clone();
            z.id = "raster-shared-z".into();
            z.position[0] = -0.93;
            support::bind(&mut z, "raster-shared-z");
            actual.objects.push(z);
            let mut z = oracle.objects[16].clone();
            z.id = "raster-shared-z".into();
            z.position[0] = -0.93;
            oracle.objects.push(z);
        }
        if stage == 3 {
            assets.materials[material_index].surface.alpha_mode = RenderAlphaMode::Blend;
            assets.materials[material_index].surface.base_color[3] = 0.5;
            oracle.objects[16].material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
            oracle.objects[16].material.inline_surface.base_color[3] = 0.5;
        }
        assets.materials[material_index].revision += 1;
        renderer.set_assets(&assets);
        renderer.set_scene(&actual);
        let pending = life_support::pending(&mut renderer, &context, &actual, true);
        let after = measure::owners(&renderer);
        life_support::assert_reused(&before, &after, None);
        let additions = after
            .iter()
            .filter(|new| !before.iter().any(|old| same(old, new)))
            .collect::<Vec<_>>();
        assert!(!additions.is_empty(), "真实新栅格状态必须有实际增量PSO");
        assert!(
            additions.iter().all(|v| v.selected == [program]),
            "其它program不能因为同family的状态变化建PSO"
        );
        let raster = if stage == 1 { 1 } else { 3 };
        assert!(additions.iter().all(|v| v.raster == raster));
        if stage == 3 {
            assert!(
                additions.iter().all(|v| v.domain < 3 && v.role == 2),
                "仅Transparent角色新增，Direct和AOV仍由同槽Opaque实例使用"
            );
            assert_eq!(additions.len(), 1);
        } else {
            assert!(additions.iter().any(|v| v.domain < 3 && v.role == 0));
            assert!(additions.iter().any(|v| v.domain >= 3));
        }
        let old = capture::submit(held, &context, &format!("{label}-held-stage{stage}"));
        capture::equal_surface(&old, &expected);
        let image = capture::submit(pending, &context, &format!("{label}-stage{stage}"));
        expected = life_support::reference(
            &context,
            &f,
            &oracle,
            true,
            &format!("{label}-builtin{stage}"),
        );
        capture::equal_surface(&image, &expected);
        support::visible(
            &image,
            if stage == 2 {
                19
            } else if stage == 3 {
                18
            } else {
                17
            },
        );
        records.push(serde_json::json!({"stage":stage,"expected_raster":raster,"before":facts(&before),"after":facts(&after),
            "new_owner_count":additions.len(),"diagnostics":renderer.diagnostics()}));
    }
    // 同一最终混合状态改为CAD视图，真实覆盖有序AOV及Wind专用域。
    let mut cad_requests = super::super::super::fixture::requests(&actual);
    cad_requests[0].profile = crate::canvas::RenderCanvasProfile::Cad;
    let cad = capture::submit(
        capture::encode(&mut renderer, &context, &cad_requests).unwrap(),
        &context,
        &format!("{label}-cad-actual"),
    );
    let mut reference = fixture::renderer(&context, &f);
    reference.set_scene(&oracle);
    let cad_builtin = capture::submit(
        capture::encode(&mut reference, &context, &cad_requests).unwrap(),
        &context,
        &format!("{label}-cad-builtin"),
    );
    capture::equal_surface(&cad, &cad_builtin);
    support::visible(&cad, 18);
    let final_pending = life_support::pending(&mut renderer, &context, &actual, true);
    drop(renderer);
    capture::equal_surface(
        &capture::submit(final_pending, &context, &format!("{label}-final")),
        &expected,
    );
    assert_eq!(counter.live(), 0);
    fact(
        &format!("{label}-facts"),
        serde_json::json!({"attributes":attributes,"program":program,"program_count":16,
        "stages":records,"cad_actual_builtin":true,"final_live":counter.live(),"scope":"同程序多实例，逐raster/role实际Owner而非阈值推测"}),
    );
}
