//! 公开Canvas的联合拒绝、命名域保留与释放reader后重试。
use super::*;

#[test]
#[ignore = "真实GPU：public Canvas三版本producer预算拒绝前资产/Scene/scope不提交，释放旧reader后retry/fresh"]
fn public_canvas_producer_budget_rejects_joint_full_scene_and_asset_changes() {
    let (device, queue) = device(false);
    for change_assets in [false, true] {
        let label = format!("joint-preflight-assets{change_assets}");
        let old_assets = super::texture_uploads::assets([180, 30, 20, 255], 1, [4, 4]);
        let next_assets = if change_assets {
            super::texture_uploads::assets([30, 20, 180, 255], 2, [4, 4])
        } else {
            old_assets.clone()
        };
        let old_scene = super::texture_uploads::scene();
        let mut next_scene = old_scene.clone();
        for index in 1..20 {
            let mut object = old_scene.objects[0].clone();
            object.id = format!("future-{index}");
            object.position = [0.03 * index as f32, 0.01 * index as f32, 0.0];
            next_scene.objects.push(object);
        }
        let limits = device.limits();
        let old_catalog = support::catalog_bytes(1, &limits);
        let next_catalog = support::catalog_bytes(20, &limits);
        // 独立完整floor-mip/slab公式；quota恰含current80+future96+两个不同catalog。
        let quota = support::view_bytes(80, &limits)
            + support::view_bytes(96, &limits)
            + old_catalog
            + next_catalog;
        let config = support::config(quota);
        let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.set_assets(&old_assets);
        let old_log = CanvasSceneChangeLog::default();
        renderer.sync_scene(&old_scene, &old_log).unwrap();
        let initial = frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        super::image::save(&format!("{label}-initial"), "rgba16f", &initial.hdr);
        assert!(renderer.scene.pipelines.storage_instances);
        let account = renderer.scene.occlusion.test_budget();
        assert_eq!(
            account.used_bytes(),
            support::view_bytes(64, &limits) + old_catalog
        );
        let catalog = renderer.scene.occlusion.test_catalog_buffers().unwrap();
        assert_eq!(
            catalog.iter().map(|(buffer, _)| buffer.size()).sum::<u64>(),
            old_catalog
        );
        drop(catalog);
        let held64 = frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        let middle = frame::encode(&mut renderer, &device, &queue, [80, 80])
            .unwrap()
            .submit(&device, &queue);
        super::image::save(&format!("{label}-middle"), "rgba16f", &middle.hdr);
        resident_texture::support::settle(&mut renderer, &device);
        assert_eq!(
            account.used_bytes(),
            support::view_bytes(64, &limits) + support::view_bytes(80, &limits) + old_catalog
        );
        if change_assets {
            renderer.set_assets(&next_assets);
        }
        // 真正公共新来源日志触发scope reset；预检失败不能提前安装新命名域。
        let next_log = CanvasSceneChangeLog::default();
        renderer.sync_scene(&next_scene, &next_log).unwrap();
        assert!(renderer.scene.instance_buffers.scope_reset_pending());
        let before = state::snapshot(&renderer);
        let buffers = state::object_buffers(&renderer);
        assert_eq!(buffers.len(), 7, "必须具有全部五张Storage表及真实VB/IB");
        // VB/IB仅支持生产用途；五张Storage表具有COPY_SRC，可独立证明未提前写入。
        let buffer_bytes = buffers
            .iter()
            .skip(2)
            .map(|b| support::read_buffer(b, &device, &queue))
            .collect::<Vec<_>>();
        let bindings = state::material_bindings(&renderer);
        let texture = resident_texture::support::owner(&renderer, "paint");
        let texture_bytes = resident_texture::raw::mip(&texture, 0, &device, &queue);
        let dirty = support::dirty(&renderer);
        let fees = support::fees(&renderer);
        let diagnostics = serde_json::to_value(renderer.diagnostics()).unwrap();
        let revision = renderer.scene.occlusion_mesh_revision;
        let live = account.used_bytes();
        for attempt in 0..2 {
            let error = frame::encode(&mut renderer, &device, &queue, [96, 96])
                .err()
                .expect("held64必须令全新view/catalog容量超限");
            let raw = buffers
                .iter()
                .skip(2)
                .map(|b| support::read_buffer(b, &device, &queue))
                .collect::<Vec<_>>();
            support::save_rejection(
                &format!("{label}-reject{attempt}"),
                &error,
                [
                    live,
                    account.used_bytes(),
                    revision,
                    renderer.scene.occlusion_mesh_revision,
                ],
                renderer.scene.instance_buffers.scope_reset_pending(),
                &raw,
            );
            assert!(
                matches!(
                    error,
                    CanvasRenderError::GpuResourceBudgetExceeded {
                        resource: "当前帧遮挡producer全部活版本逻辑容量",
                        ..
                    }
                ),
                "{error:?}"
            );
            assert_eq!(state::snapshot(&renderer), before);
            assert_eq!(state::object_buffers(&renderer), buffers);
            assert_eq!(state::material_bindings(&renderer), bindings);
            assert_eq!(
                resident_texture::support::owner(&renderer, "paint").0,
                texture.0
            );
            let texture_actual = resident_texture::raw::mip(&texture, 0, &device, &queue);
            super::image::save(
                &format!("{label}-reject{attempt}-texture"),
                "rgba",
                &texture_actual,
            );
            assert_eq!(texture_actual, texture_bytes, "旧asset Texture不能提前改写");
            assert_eq!(raw, buffer_bytes, "不能只凭同句柄证明没有GPU写入");
            assert_eq!(support::dirty(&renderer), dirty);
            assert_eq!(support::fees(&renderer), fees, "全部未来域预留随拒绝退款");
            assert_eq!(
                serde_json::to_value(renderer.diagnostics()).unwrap(),
                diagnostics,
                "拒绝不能覆盖最近成功帧诊断"
            );
            assert!(renderer.scene.instance_buffers.scope_reset_pending());
            assert_eq!(renderer.scene.occlusion_mesh_revision, revision);
            assert_eq!(account.used_bytes(), live, "dropped纯plan全额退款");
        }
        drop(bindings);
        drop(buffers);
        drop(texture);
        drop(held64);
        resident_texture::support::settle(&mut renderer, &device);
        assert_eq!(
            account.used_bytes(),
            support::view_bytes(80, &limits) + old_catalog
        );
        let actual = frame::encode(&mut renderer, &device, &queue, [96, 96])
            .unwrap()
            .submit(&device, &queue);
        let mut fresh = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        fresh.set_display_style(CanvasDisplayStyle::Shaded);
        fresh.set_assets(&next_assets);
        fresh.set_scene(&next_scene);
        let expected = frame::encode(&mut fresh, &device, &queue, [96, 96])
            .unwrap()
            .submit(&device, &queue);
        frame::compare(&format!("{label}-retry"), &actual, &expected);
        resident_texture::support::settle(&mut renderer, &device);
        assert_eq!(
            account.used_bytes(),
            support::view_bytes(96, &limits) + next_catalog
        );
        assert!(!renderer.scene.instance_buffers.scope_reset_pending());
        assert_eq!(renderer.scene.occlusion.stats().seed_candidates, 20);
        assert!(renderer.scene.instance_buffers.storage_buffers().unwrap()[2].size() >= 20 * 16);
        assert!(
            !renderer.assets_dirty
                && !renderer.scene_dirty
                && renderer.pending_instances.is_empty()
        );
        drop(renderer);
        assert_eq!(account.used_bytes(), 0, "全部真实producer owner释放后退款");
    }
}
