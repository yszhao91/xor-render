//! 主图/selection/LOD history/M1全部拒绝MAIN_HIDDEN；Shadow opt-in不能污染主链。
use super::{fixture as f, *};
use crate::canvas_wgpu::scene::gpu_tests::instance_storage::{metadata_offset, META_BYTES};
mod depth;
mod outputs;
#[test]
#[ignore = "真实GPU：隐藏caster对主图/线性空间LOD/选中与M1无泄漏，已有row政策Delta只写Meta48"]
fn shadow_casters_hidden_main_lod_seed_and_hot_policy_remain_isolated() {
    let ctx = f::context(false);
    let (scene, assets) = f::input();
    let requests = f::views(&scene);
    let mut removed = scene.clone();
    removed.objects.retain(|o| o.visible);
    for (name, spatial, lod, m1) in [
        ("linear", false, false, false),
        ("spatial", true, false, false),
        ("lod", false, true, false),
        ("m1", false, false, true),
    ] {
        let cfg = ProductionRendererConfig {
            gpu_spatial_visibility: spatial,
            gpu_occlusion_producer: m1,
            shadow_quality: ShadowQuality::Disabled,
            ..f::config(true, lod)
        };
        let mut actual = f::renderer(&ctx, &scene, &assets, cfg);
        let mut reference = f::renderer(&ctx, &removed, &assets, cfg);
        let a = f::draw(&mut actual, &ctx, &requests);
        let b = f::draw(&mut reference, &ctx, &requests);
        let label = format!("e57-main-{name}");
        f::equal(&label, &a, &b);
        f::save(&format!("{label}-recorded"), &actual, &a);
        assert!(
            actual.scene.shadow_casters.is_none(),
            "关闭Shadow不准虚挂caster生产者"
        );
        outputs::verify(&actual, &ctx, &requests, &label);
        if m1 {
            assert_eq!(
                depth::read(&actual, &ctx, &format!("{label}-actual")),
                depth::read(&reference, &ctx, &format!("{label}-removed"))
            );
        }
        // visible=true的已存row政策变化不改来源/geometry/bounds，真实Meta48 z更新。
        let tables = actual.scene.instance_buffers.storage_buffers().unwrap();
        let leases = actual.scene.instance_buffers.storage_leases().unwrap();
        let owners: [(
            wgpu::Buffer,
            crate::canvas_wgpu::resource_budget::ResourceLease,
        ); 4] = std::array::from_fn(|i| (tables[i].clone(), leases[i].clone()));
        let before = f::words(&ctx, &owners[3].0, &format!("{label}-delta-meta-before"));
        let revision = actual.scene_revision();
        actual
            .apply_instance_delta(&crate::canvas_scene::CanvasInstanceDelta {
                base_revision: revision,
                revision: revision + 1,
                updates: vec![crate::canvas_scene::CanvasInstanceUpdate {
                    object_id: "ignore-layer".into(),
                    shadow_caster_policy: Some(CanvasShadowCasterPolicy::CameraVisible),
                    ..Default::default()
                }],
            })
            .unwrap();
        let after = f::draw(&mut actual, &ctx, &requests);
        f::equal(&format!("{label}-delta-main"), &after, &a);
        let current = actual.scene.instance_buffers.storage_buffers().unwrap();
        for (old, new) in owners.iter().zip(current) {
            assert_eq!(&old.0, new);
        }
        let meta = f::words(&ctx, current[3], &format!("{label}-delta-meta-after"));
        let mut expected = before.clone();
        let refs = f::words(&ctx, current[2], &format!("{label}-delta-refs"));
        let draw = actual
            .scene
            .mesh
            .instance_objects
            .iter()
            .position(|id| id.as_deref() == Some("ignore-layer"))
            .unwrap();
        expected[metadata_offset(&refs, draw) + 6] = 0;
        assert_eq!(meta, expected, "仅原Meta48.z政策位更新，xy/identity不改");
        let d = actual.diagnostics();
        assert_eq!(d.uploaded_instance_bytes, META_BYTES);
        assert_eq!(d.uploaded_bounds_bytes, 0);
        assert_eq!(d.uploaded_vertex_bytes + d.uploaded_index_bytes, 0);
        assert!(!d.scene_mesh_rebuilt);
        assert!(!d.spatial.tree_rebuilt);
        assert_eq!(d.spatial.uploaded_node_bytes, 0);
        f::save(&format!("{label}-delta-actual"), &actual, &after);
    }
}
