//! 同合同两route各source/decode同Device；取消集中Storage，不重复旧GPU矩阵。
use super::{fixture as f, *};
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

#[test]
#[ignore = "真实GPU：typed包进入两实际route，五槽尾/MaskShadow/LOD页复用/稳定零资产Copy/直接取消与原ledger退款"]
fn runtime_render_asset_package_roundtrip_consumes_real_gpu_resources() {
    let (scene, assets, options) = data::input();
    validate_render_scene_assets(&scene, &assets).unwrap();
    let encoded =
        encode_render_asset_package(&assets, &options, RenderAssetPackageLimits::default())
            .unwrap();
    let loaded = decode_render_asset_package(
        encoded.metadata(),
        encoded.payload(),
        RenderAssetPackageLimits::default(),
    )
    .unwrap();
    validate_render_scene_assets(&scene, &loaded.assets).unwrap();
    assert_eq!(loaded.options, options);
    assert!(Arc::ptr_eq(
        &loaded.assets.meshes[0].vertices,
        &loaded.assets.meshes[1].vertices
    ));
    assert!(Arc::ptr_eq(
        &loaded.assets.meshes[0].indices,
        &loaded.assets.meshes[1].indices
    ));
    assert!(loaded.assets.meshes[0].submeshes[0].edge_indices.is_none());
    assert!(loaded.assets.meshes[0].submeshes[1]
        .edge_indices
        .as_ref()
        .unwrap()
        .is_empty());
    assert_eq!(
        loaded.assets.meshes[0].vertices[0].uv[0].to_bits(),
        (-0.0f32).to_bits()
    );
    super::super::image::save("e53-runtime-package", "metadata", encoded.metadata());
    super::super::image::save("e53-runtime-package", "payload", encoded.payload());
    f::json(
        "e53-runtime-package",
        serde_json::json!({"package_stats":{"metadata_bytes":loaded.stats.metadata_bytes,"payload_bytes":loaded.stats.payload_bytes,
        "vertex_banks":loaded.stats.vertex_bank_count,"index_banks":loaded.stats.index_bank_count,"byte_banks":loaded.stats.byte_bank_count},
        "metadata_sha256":encoded.metadata_sha256(),"payload_sha256":encoded.payload_sha256(),"options":format!("{:?}",loaded.options),
        "claim":"typed package restored real consumers; performance/nativeRuntime remains separate"}),
    );
    for attributes in [false, true] {
        let context = super::super::data_layers::fixture::context(attributes);
        let route = if attributes { "attributes" } else { "storage" };
        let prefix = format!("e53-runtime-{route}");
        let mut source = f::renderer(&context, &scene, &assets, options);
        let mut decoded = f::renderer(&context, &scene, &loaded.assets, loaded.options);
        assert_eq!(source.scene.pipelines.storage_instances, !attributes);
        assert_eq!(decoded.scene.pipelines.storage_instances, !attributes);
        let original = f::draw(&mut source, &context, &scene);
        let actual = f::draw(&mut decoded, &context, &scene);
        f::equal(&format!("{prefix}-first"), &actual, &original);
        assert_eq!(
            observation::save(&source, &context, &assets, &format!("{prefix}-source")),
            observation::save(
                &decoded,
                &context,
                &loaded.assets,
                &format!("{prefix}-decoded")
            )
        );
        assert_eq!(
            observation::shadow(&source, &context, &format!("{prefix}-source-shadow")),
            observation::shadow(&decoded, &context, &format!("{prefix}-decoded-shadow")),
            "原typed source与冷decode真实Mask/Opaque Shadow"
        );
        let owners = lifetime::Owners::new(&decoded, &loaded.assets);
        let stable_source = f::draw(&mut source, &context, &scene);
        let stable = f::draw(&mut decoded, &context, &scene);
        f::equal(&format!("{prefix}-stable"), &stable, &stable_source);
        assert_eq!(actual.output, stable.output);
        assert_eq!(actual.hdr, stable.hdr);
        lifetime::stable(&source, &format!("{prefix}-source-zero-uploads"));
        lifetime::stable(&decoded, &format!("{prefix}-decoded-zero-uploads"));
        owners.assert_same(&decoded, &loaded.assets);
        drop(owners);
        let final_reference = if !attributes {
            cancellation(
                &context,
                &mut source,
                &mut decoded,
                &scene,
                &loaded.assets,
                &stable,
                &prefix,
            )
        } else {
            stable_source
        };
        let source_accounts = lifetime::Ledgers::new(&source);
        let accounts = lifetime::Ledgers::new(&decoded);
        accounts.save(&format!("{prefix}-before-drop-ledgers"));
        let last = f::encode(&mut decoded, &context, &scene);
        drop((source, decoded));
        accounts.held();
        accounts.save(&format!("{prefix}-held-command-ledgers"));
        // 释放renderer后才提交既有末帧，真实绘制继续读取原配对owners。
        let last_output = last.submit(&context);
        f::equal(
            &format!("{prefix}-old-command"),
            &last_output,
            &final_reference,
        );
        super::super::target_budget::support::wait(context.device());
        source_accounts.zero();
        accounts.zero();
        source_accounts.save(&format!("{prefix}-source-final-ledgers"));
        accounts.save(&format!("{prefix}-decoded-final-ledgers"));
    }
}

fn cancellation(
    context: &Arc<GpuContext>,
    source: &mut WgpuCanvasRenderer,
    decoded: &mut WgpuCanvasRenderer,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    stable: &f::Capture,
    prefix: &str,
) -> f::Capture {
    let owners = lifetime::Owners::new(decoded, assets);
    let changed = |renderer: &mut WgpuCanvasRenderer| {
        let revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision: revision,
                revision: revision + 1,
                updates: vec![CanvasInstanceUpdate {
                    object_id: "fine-a".into(),
                    position: Some([-0.5, 0.45, 0.0]),
                    ..Default::default()
                }],
            })
            .unwrap();
    };
    changed(decoded);
    let canceled = f::encode(decoded, context, scene);
    // 没有其他有效Pending，不插submit/readback；本次唯一Delta Copy确实全取消。
    drop(canceled);
    assert!(decoded.material_texture_residency_status().pending);
    let recovered = f::draw(decoded, context, scene);
    changed(source);
    let expected = f::draw(source, context, scene);
    assert_ne!(recovered.hdr, stable.hdr, "真实TRS Delta实际改变包场景");
    f::equal(&format!("{prefix}-cancel-recovered"), &recovered, &expected);
    assert!(!decoded.material_texture_residency_status().pending);
    owners.assert_rebuilt(decoded, assets);
    assert_eq!(
        observation::save(
            source,
            context,
            assets,
            &format!("{prefix}-recovered-source")
        ),
        observation::save(
            decoded,
            context,
            assets,
            &format!("{prefix}-recovered-decoded")
        )
    );
    f::json(
        &format!("{prefix}-cancel-diagnostics"),
        serde_json::json!({"actual_recovery":decoded.diagnostics(),"actual_status":decoded.material_texture_residency_status()}),
    );
    drop(owners);
    expected
}
