//! 原完整XY∩Z和新目录读取完全相同源序，HDR与Surface逐字节一致。
use super::*;
pub(super) fn words(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let mut tags = [0; 3];
    for count in [31, 32, 33, 1024, 1025] {
        let (mut scene, assets) = fixture::data(payload, count, false);
        let requests = fixture::requests(&scene);
        let mut baseline = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Disabled,
            0,
            SceneMsaaMode::Disabled,
            fixture::baseline_limit(count, 1),
        );
        let mut directory = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Disabled,
            0,
            SceneMsaaMode::Disabled,
            64 * 1024 * 1024,
        );
        let reference = capture::encode(&mut baseline, context, &requests)
            .submit(context, &format!("e76-word{count}-baseline"));
        let actual = capture::encode(&mut directory, context, &requests)
            .submit(context, &format!("e76-word{count}-directory"));
        assert_eq!(actual, reference, "同完整灯集合及源序必须严格相等");
        assert_eq!(baseline.diagnostics().local_lighting.directory_views, 0);
        let active = count > 32;
        inspection::graph(&directory, active);
        assert_eq!(
            directory.diagnostics().local_lighting.directory_views,
            u32::from(active)
        );
        if active {
            let counts = inspection::inspect(&directory, context);
            for i in 0..3 {
                tags[i] += counts[i];
            }
            assert!(
                directory
                    .diagnostics()
                    .scene_programs
                    .frame_created_pipelines
                    >= 4
            );
        }
        let stable = capture::encode(&mut directory, context, &requests)
            .submit(context, &format!("e76-word{count}-stable"));
        assert_eq!(stable, actual);
        assert_eq!(
            directory.diagnostics().local_lighting.uploaded_light_bytes,
            0
        );
        assert_eq!(
            directory
                .diagnostics()
                .scene_programs
                .frame_created_pipelines,
            0
        );
        assert_eq!(
            directory.diagnostics().local_lighting.bind_groups_created,
            0
        );
        scene.lights[count - 1].color = [1., 0.1, 0.1];
        baseline.set_scene(&scene);
        directory.set_scene(&scene);
        let reference = capture::encode(&mut baseline, context, &requests)
            .submit(context, &format!("e76-word{count}-last-baseline"));
        let changed = capture::encode(&mut directory, context, &requests)
            .submit(context, &format!("e76-word{count}-last-directory"));
        assert_ne!(changed.hdr, actual.hdr, "最后词的源灯必须实际影响HDR");
        assert_eq!(changed, reference);
        assert_eq!(
            directory.diagnostics().local_lighting.uploaded_light_bytes,
            64
        );
    }
    assert!(
        tags[1] > 0 && tags[2] > 0,
        "真实候选必须产生Compact及Empty，不能仅创建程序"
    );
    super::super::image::save(
        "e76-production-directory-tags",
        "json",
        &serde_json::to_vec(&tags).unwrap(),
    );
}
pub(super) fn attributes(payload: &xor_asset::TexturePayload) {
    let context = super::super::shared_surface::fixture::context(true);
    let (mut scene, assets) = fixture::data(payload, 4, true);
    let requests = fixture::requests(&scene);
    let mut actual = fixture::renderer(
        &context,
        &scene,
        &assets,
        SpecularAaMode::TextureFootprint,
        0,
        SceneMsaaMode::Msaa4x,
        64 * 1024 * 1024,
    );
    let active =
        capture::encode(&mut actual, &context, &requests).submit(&context, "e76-attrs4-coat");
    assert!(!actual.scene.pipelines.storage_instances);
    assert_eq!(actual.diagnostics().local_lighting.directory_views, 0);
    assert_eq!(actual.diagnostics().local_lighting.uniform_local_lights, 4);
    assert_eq!(actual.diagnostics().local_lighting.compute_dispatches, 0);
    scene.lights[3].color = [1., 0.1, 0.1];
    actual.set_scene(&scene);
    let changed =
        capture::encode(&mut actual, &context, &requests).submit(&context, "e76-attrs4-last");
    assert_ne!(active.hdr, changed.hdr);
    let rows = actual.scene.local_lighting.table.rows.clone();
    scene.lights.push(scene.lights[0].clone());
    scene.lights[4].id = "fifth-strict".into();
    actual.set_scene(&scene);
    assert!(capture::try_encode(&mut actual, &context, &requests).is_err());
    assert_eq!(
        actual.scene.local_lighting.table.rows, rows,
        "弱设备不准截成四灯发布"
    );
}
